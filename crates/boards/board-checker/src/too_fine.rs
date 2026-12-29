//! What is finer than a manufacturer can make it, whatever the rules of the board say (D124, A544).

use std::{
    borrow::Borrow,
    cmp::Reverse,
    collections::{HashMap, hash_map::Entry},
};

use allsmith_copper_geometry::{CopperShape, RegionMap};
use allsmith_electronics_model::{AreaKind, Bounds, CopperLayer, Layer, Length, NetName, Patch, Region};
use allsmith_electronics_state::{BoardItem, BoardProblem, BoardRule, FootprintOwner, Severity, Sizes};

use crate::{
    clash::{Clash, are_one_net},
    findings::{Finding, MOST_COUNTED, sizes},
    ground::{Ground, TOLERANCE, can_have_net, is_pad, order},
    lines::lines,
    names::{about, mm},
    nearest::Nearest,
    pairs::copper_around,
};

/// Nobody reads more of them before the board is changed.
const MOST_SHOWN: usize = 20;

/// Tracks, gaps and copper areas that are too narrow.
#[derive(Debug, Clone, PartialEq)]
pub struct TooFine {
    pub total: usize,
    /// The worst comes first.
    pub worst: Vec<BoardProblem>,
}

/// How narrow tracks and gaps can be on a layer.
type Least<'l> = &'l dyn Fn(CopperLayer) -> Length;

struct Place<'a> {
    rule: BoardRule,
    /// So much is there of what is needed.
    part: f64,
    describe: Box<dyn Fn() -> Finding + 'a>,
}

/// What somebody corrects as a whole. A track has many pieces and a component many pads, and nobody wants to read about
/// each of them.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Whole<'a> {
    /// All its tracks and vias.
    Net(&'a NetName),
    Component(FootprintOwner),
    Single(BoardItem),
}

/// Each whole is one mistake, and so are two that come too near to each other. It is shown where it is worst.
#[derive(Default)]
struct Places<'a> {
    known: HashMap<(BoardRule, [Whole<'a>; 2]), usize>,
    places: Vec<Place<'a>>,
}

pub fn finer_than(ground: &Ground, least: Least) -> TooFine {
    let mut places = Places::default();
    check_lines(ground, least, &mut places);
    check_areas(ground, least, &mut places);
    check_gaps(ground, least, &mut places);
    check_gaps_of_areas(ground, least, &mut places);
    places.into_worst()
}

/// Of tracks, and of whatever else is drawn or written in copper.
fn check_lines<'a>(ground: &'a Ground, least: Least, places: &mut Places<'a>) {
    let is_drawn = |shape: &&CopperShape| !is_pad(shape.item) && !matches!(shape.item, BoardItem::Via(_));
    for shape in ground.shapes().filter(is_drawn) {
        // The border of something filled is as wide as all of it.
        let is_line = |patch: &Patch| patch.core.len() < 3;
        let thinnest = shape.patches.iter().min_by_key(|patch| patch.radius);
        let Some(line) = thinnest.filter(|_| shape.patches.iter().all(is_line)) else { continue };
        let Some(layer) = strictest(shape.layers.iter().filter_map(Layer::copper), least) else { continue };
        let sizes = Sizes { measured: Length::from_nm(2 * line.radius), needed: least(layer) };
        places.add([Whole::of(shape); 2], BoardRule::TrackWidth, sizes, move || {
            let name = ground.name_of_copper(shape.item, shape.net.as_ref());
            let what = if matches!(shape.item, BoardItem::Track(_)) { "is" } else { "has lines that are" };
            Finding {
                items: vec![shape.item],
                at: line.bounds().unwrap_or(shape.bounds).center(),
                layer: Some(Layer::Copper(layer)),
                sizes: Some(sizes),
                text: format!(
                    "{name} {what} {} wide, but at least {} are needed",
                    mm(sizes.measured),
                    mm(sizes.needed)
                ),
            }
        });
    }
}

/// Nobody looks for the narrowest place of an area, but its own rule says how narrow that can be.
fn check_areas<'a>(ground: &'a Ground, least: Least, places: &mut Places<'a>) {
    let board = &ground.state.board;
    for area in &board.areas {
        let AreaKind::Copper { fill, .. } = &area.kind else { continue };
        let Some(layer) = strictest(area.layers.copper(board.copper_layers), least) else { continue };
        let sizes = Sizes { measured: fill.min_width, needed: least(layer) };
        let item = BoardItem::Area(area.id);
        places.add([Whole::Single(item); 2], BoardRule::TrackWidth, sizes, move || {
            let name = ground.area(area.id);
            let (measured, needed) = (mm(sizes.measured), mm(sizes.needed));
            Finding {
                items: vec![item],
                at: area.outline.first().copied().unwrap_or_default(),
                layer: Some(Layer::Copper(layer)),
                sizes: Some(sizes),
                text: format!("{name} may get as narrow as {measured}, but at least {needed} are needed"),
            }
        });
    }
}

fn check_gaps<'a>(ground: &'a Ground, least: Least, places: &mut Places<'a>) {
    let mut touching = 0;
    for shape in ground.shapes() {
        let own = || shape.layers.iter().filter_map(Layer::copper);
        let Some(reach) = strictest(own(), least).map(|layer| least(layer).nm()) else { continue };
        for other in copper_around(ground, shape, reach).filter(|other| order(shape.item) < order(other.item)) {
            let shared = own().filter(|layer| other.layers.contains(Layer::Copper(*layer)));
            let Some(layer) = strictest(shared, least) else { continue };
            let needed = least(layer).nm();
            let Some(clash) = Clash::nearer_than(needed, layer, ground, shape, other) else { continue };
            if clash.gap > 0.0 {
                let sizes = sizes(clash.gap, needed);
                let both = [Whole::of(shape), Whole::of(other)];
                places.add(both, BoardRule::Clearance, sizes, move || clash.finding(ground));
                continue;
            }
            // The check of the board says so. With this many of them, looking on could take minutes.
            touching += 1;
            if touching == MOST_COUNTED {
                return;
            }
        }
    }
}

/// An area keeps the same distance to all that it does not belong to, so that is one mistake.
fn check_gaps_of_areas<'a>(ground: &'a Ground, least: Least, places: &mut Places<'a>) {
    let areas: Vec<_> = ground.state.areas.iter().zip(ground.fills()).collect();
    for (index, &(filled, map)) in areas.iter().enumerate() {
        let (own, layer, needed) = (BoardItem::Area(filled.area), filled.layer, least(filled.layer));
        let Some(bounds) = bounds_of(&filled.pieces).map(|bounds| bounds.grown(needed.nm())) else { continue };
        let is_foreign = |item, net| !are_one_net((own, &filled.net), (item, net));
        // An area runs over what a footprint draws to join its net with others.
        let is_joined = |shape: &CopperShape| {
            !can_have_net(shape.item) && filled.net.as_ref().is_some_and(|net| shape.tied.contains(net))
        };

        let shapes = ground.copper.near(layer, bounds).filter(|shape| ground.is_on_board(shape.item));
        let shapes = shapes.filter(|shape| is_foreign(shape.item, &shape.net) && !is_joined(shape));
        let patches = shapes.flat_map(|shape| shape.patches.iter().map(move |patch| (patch, shape)));
        let of_shapes = narrowest(map, needed, patches);
        let of_shapes = of_shapes.map(|(nearest, shape)| (own, nearest, shape.item, shape.net.as_ref()));

        let others = areas[index + 1..].iter().map(|(other, _)| other);
        let others = others.filter(|other| other.layer == layer && is_foreign(BoardItem::Area(other.area), &other.net));
        let others = others.filter(|other| bounds_of(&other.pieces).is_some_and(|other| other.overlaps(&bounds)));
        let of_areas = others.filter_map(|other| {
            let sides = other.pieces.iter().flat_map(Region::rings).flat_map(lines);
            let (nearest, ()) = narrowest(map, needed, sides.map(|[from, to]| (Patch::line(from, to, 0), ())))?;
            let other = BoardItem::Area(other.area);
            Some((other, nearest, other, None))
        });

        for (partner, nearest, other, net) in of_shapes.into_iter().chain(of_areas) {
            let sizes = sizes(nearest.gap(), needed.nm());
            places.add([own, partner].map(Whole::Single), BoardRule::Clearance, sizes, move || {
                let (name, other_name) = (ground.name_of_copper(own, None), ground.name_of_copper(other, net));
                let (measured, needed) = (about(sizes.measured), mm(sizes.needed));
                Finding {
                    items: vec![own, other],
                    at: nearest.middle(),
                    layer: Some(Layer::Copper(layer)),
                    sizes: Some(sizes),
                    text: format!("{name} is {measured} away from {other_name}, but {needed} are needed"),
                }
            });
        }
    }
}

/// Where one of the patches comes nearest to the copper of an area without touching it, if that is near at all.
fn narrowest<P: Borrow<Patch>, T>(
    map: &RegionMap,
    reach: Length,
    patches: impl Iterator<Item = (P, T)>,
) -> Option<(Nearest, T)> {
    let near = patches.filter_map(|(patch, of)| {
        let patch = patch.borrow();
        let nearest = Nearest::to_lines(patch, map.edges_within(patch.bounds()?.grown(reach.nm())))?;
        (nearest.gap() > 0.0).then_some((nearest, of))
    });
    near.min_by(|(a, _), (b, _)| a.gap().total_cmp(&b.gap()))
}

fn bounds_of(pieces: &[Region]) -> Option<Bounds> {
    Bounds::of(pieces.iter().flat_map(|piece| piece.outline.iter().copied()))
}

/// The layer where the copper has to be widest. Of several, the one nearest to the front.
fn strictest(layers: impl Iterator<Item = CopperLayer>, least: Least) -> Option<CopperLayer> {
    layers.min_by_key(|layer| Reverse(least(*layer)))
}

impl<'a> Whole<'a> {
    fn of(shape: &'a CopperShape) -> Self {
        match (shape.item, &shape.net) {
            (BoardItem::Track(_) | BoardItem::Via(_), Some(net)) => Self::Net(net),
            (item, _) => item.owner().map_or(Self::Single(item), Self::Component),
        }
    }
}

impl<'a> Places<'a> {
    fn add(
        &mut self,
        mut both: [Whole<'a>; 2],
        rule: BoardRule,
        Sizes { measured, needed }: Sizes,
        describe: impl Fn() -> Finding + 'a,
    ) {
        if (needed - measured).nm() <= TOLERANCE {
            return;
        }
        let place = Place { rule, part: measured.nm() as f64 / needed.nm() as f64, describe: Box::new(describe) };
        both.sort();
        match self.known.entry((rule, both)) {
            Entry::Vacant(free) => {
                free.insert(self.places.len());
                self.places.push(place);
            }
            Entry::Occupied(known) => {
                let known = &mut self.places[*known.get()];
                if place.part < known.part {
                    *known = place;
                }
            }
        }
    }

    fn into_worst(mut self) -> TooFine {
        self.places.sort_by(|a, b| a.part.total_cmp(&b.part));
        let worst = self.places.iter().take(MOST_SHOWN).map(|place| {
            let problem = (place.describe)().into_problem(place.rule);
            BoardProblem { severity: Severity::Warning, ..problem }
        });
        TooFine { total: self.places.len(), worst: worst.collect() }
    }
}
