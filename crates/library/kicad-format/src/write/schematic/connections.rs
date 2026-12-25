//! What joins pins on a page: wires, dots and names.

use std::collections::BTreeSet;

use allsmith_electronics_model::{Frame, NetName, Page, PinUse, Point, Size, Turn};

use super::{lines::Lines, places::Places, places::rounded, standing::Standing};
use crate::{
    effects::USUAL_SIZE,
    left_out::LeftOuts,
    write::{grid::Grid, ids::derived, list::Lists, names::Names},
};

/// KiCad has a list of the other sheets with the same name at every global label, and hides it unless asked.
const REFERENCES: (&str, &str) = ("Intersheetrefs", "${INTERSHEET_REFS}");

struct Label<'a> {
    id: String,
    net: &'a NetName,
    at: Point,
    turn: Turn,
}

/// Everything of a page, at places that KiCad can hold.
#[derive(Default)]
pub(super) struct Connections<'a> {
    wires: Vec<(String, [Point; 2])>,
    dots: BTreeSet<Point>,
    /// Pins that are meant to stay open.
    open: BTreeSet<Point>,
    labels: Vec<Label<'a>>,
    moved: usize,
    too_close: usize,
    has_too_many_slanted: bool,
}

impl<'a> Connections<'a> {
    /// `dots` are those that the netlist has for the page.
    pub fn new(page: &'a Page, on_page: &[&'a Standing<'a>], dots: &[Point]) -> Self {
        let mut found = Self::default();
        let mut places = Places::default();
        let mut wires: Vec<(String, (Point, Point))> = Vec::new();
        for standing in on_page.iter().copied() {
            for (at, written) in pin_ends(standing) {
                places.add_pin(at, written);
            }
        }
        for standing in on_page.iter().copied() {
            found.add_names(standing, &mut places, &mut wires);
        }
        wires.extend(page.wires.iter().map(|wire| (wire.id.to_string(), (wire.from, wire.to))));
        for label in &page.labels {
            found.labels.push(Label { id: label.id.to_string(), net: &label.net, at: label.at, turn: label.turn });
        }
        let ends = wires.iter().flat_map(|(_, (from, to))| [*from, *to]);
        for at in ends.chain(found.labels.iter().map(|label| label.at)) {
            places.add(at);
        }
        found.cut(page, wires, &places);
        found.dots.extend(dots);
        found.dots = found.dots.iter().map(|at| places.of(*at)).collect();
        found.open = found.open.iter().map(|at| places.of(*at)).collect();
        found.labels.iter_mut().for_each(|label| label.at = places.of(label.at));
        (found.moved, found.too_close) = (places.moved(), places.too_close());
        found
    }

    /// The names that are written at pins, each at a wire of its own, and the marks at open ones.
    fn add_names(
        &mut self,
        standing: &'a Standing<'a>,
        places: &mut Places,
        wires: &mut Vec<(String, (Point, Point))>,
    ) {
        let Some((component, unit)) = standing.component.zip(standing.unit()) else { return };
        let turn = |turn: Turn| turned(turn, standing.place.turn, standing.place.mirrored);
        // Several pins with one number can be drawn at one place.
        let mut known = BTreeSet::new();
        for (index, (pin, (at, written))) in unit.pins.iter().zip(pin_ends(standing)).enumerate() {
            match component.pins.get(&pin.number) {
                Some(PinUse::Net { net, length }) => {
                    let outwards = turn(pin.turn + Turn::Half);
                    let end = |from: Point, length| Frame::new(from, outwards.into()).point(Point::nm(length, 0));
                    let to = end(at, length.nm());
                    if !known.insert((at, to, net)) {
                        continue;
                    }
                    places.add_pin(to, end(written, Grid::SYMBOL.length(*length).nm()));
                    let id = |what: &str| derived(&format!("{}:pin:{index}:{what}", standing.id));
                    wires.push((id("wire"), (at, to)));
                    self.labels.push(Label { id: id("label"), net, at: to, turn: outwards });
                }
                Some(PinUse::Unused) => {
                    self.open.insert(at);
                }
                None => {}
            }
        }
    }

    fn cut(&mut self, page: &Page, wires: Vec<(String, (Point, Point))>, places: &Places) {
        let ends: Vec<(Point, Point)> = wires.iter().map(|(_, ends)| *ends).collect();
        let lines = Lines::new(&ends, places).unwrap_or_else(|| {
            self.has_too_many_slanted = true;
            Lines::uncut(&ends, places)
        });
        self.dots.extend(lines.overlaps);
        for ((id, _), pieces) in wires.into_iter().zip(lines.pieces) {
            for (piece, ends) in pieces.into_iter().enumerate() {
                let id = if piece == 0 { id.clone() } else { derived(&format!("{id}:{piece}")) };
                self.wires.push((id, ends));
            }
        }
        let gaps = places.gaps().iter().enumerate();
        self.wires.extend(gaps.map(|(gap, ends)| (derived(&format!("{}:gap:{gap}", page.id)), *ends)));
    }

    pub fn note_losses(&self, left_out: &mut LeftOuts, file: &str) {
        let mut add = |what: &str, count: usize| (0..count).for_each(|_| left_out.add_unwritten(what, file));
        add("places finer than KiCad counts here", self.moved);
        add("things that lie closer together than KiCad can tell apart", self.too_close);
        add("slanted wires that are too many to compare", usize::from(self.has_too_many_slanted));
    }

    pub fn write(mut self, lists: &mut Lists, page: &Page, names: &Names) {
        let of_place = |what: &str, at: &Point| derived(&format!("{}:{what}:{}:{}", page.id, at.x, at.y));
        for (id, at) in in_order(self.dots.iter().map(|at| (of_place("dot", at), *at))) {
            lists.list("junction", |lists| {
                lists.placed("at", at);
                lists.list("diameter", |lists| lists.count(0));
                lists.list("color", |lists| (0..4).for_each(|_| lists.count(0)));
                lists.id(&id);
            });
        }
        for (id, at) in in_order(self.open.iter().map(|at| (of_place("open", at), *at))) {
            lists.list("no_connect", |lists| {
                lists.placed("at", at);
                lists.id(&id);
            });
        }
        for (id, ends) in in_order(self.wires.drain(..)) {
            lists.list("wire", |lists| {
                lists.points(&ends);
                lists.list("stroke", |lists| {
                    lists.list("width", |lists| lists.count(0));
                    lists.list("type", |lists| lists.word("default"));
                });
                lists.id(&id);
            });
        }
        self.labels.sort_by(|a, b| a.id.cmp(&b.id));
        self.labels.iter().for_each(|label| label.write(lists, names));
    }
}

impl Label<'_> {
    fn write(&self, lists: &mut Lists, names: &Names) {
        // KiCad keeps the words upright, and says at which end of them the wire is.
        let side = match self.turn {
            Turn::None | Turn::Quarter => "left",
            Turn::Half | Turn::ThreeQuarters => "right",
        };
        let effects = |lists: &mut Lists| {
            lists.list("effects", |lists| {
                lists.list("font", |lists| lists.list("size", |lists| lists.size(Size::square(USUAL_SIZE))));
                lists.list("justify", |lists| lists.word(side));
            });
        };
        lists.list("global_label", |lists| {
            lists.shown(names.nets.shown(self.net), &[]);
            lists.list("shape", |lists| lists.word("passive"));
            lists.list("at", |lists| {
                lists.point(self.at);
                lists.angle(self.turn.into());
            });
            lists.flag("fields_autoplaced", true);
            effects(lists);
            lists.id(&self.id);
            lists.list("property", |lists| {
                let (name, text) = REFERENCES;
                lists.text(name);
                lists.text(text);
                lists.list("at", |lists| {
                    lists.point(self.at);
                    lists.count(0);
                });
                lists.flag("hide", true);
                lists.flag("show_name", false);
                lists.flag("do_not_autoplace", false);
                effects(lists);
            });
        });
    }
}

/// Where the pins of a unit end: here, and where KiCad draws them.
fn pin_ends(standing: &Standing) -> Vec<(Point, Point)> {
    let place = &standing.place;
    let frame = |at: Point| Frame::on_page(at, place.turn, place.mirrored);
    let (here, there) = (frame(standing.at), frame(place.at));
    let pins = standing.unit().into_iter().flat_map(|unit| &unit.pins);
    pins.map(|pin| (here.point(pin.at), there.point(rounded(pin.at)))).collect()
}

/// A direction in a symbol, as it is on the page.
fn turned(direction: Turn, by: Turn, is_mirrored: bool) -> Turn {
    let turned = direction + by;
    match turned {
        Turn::None if is_mirrored => Turn::Half,
        Turn::Half if is_mirrored => Turn::None,
        _ => turned,
    }
}

/// KiCad saves things of a kind in the order of their ids.
fn in_order<T>(items: impl Iterator<Item = (String, T)>) -> Vec<(String, T)> {
    let mut items: Vec<(String, T)> = items.collect();
    items.sort_by(|(a, _), (b, _)| a.cmp(b));
    items
}
