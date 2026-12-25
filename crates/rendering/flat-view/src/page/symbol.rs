//! Draws symbols where they stand on a page.

use std::collections::HashSet;

use allsmith_electronics_model::{
    Angle, Bounds, Caption, Component, Frame, Length, Patch, PinUse, Point, Shape, Supply, Symbol, SymbolDrawing,
    SymbolFill, SymbolText, SymbolUnit, TextPlace, TextStyle, Turn, UnitPlace,
};
use allsmith_electronics_state::PageItem;

use super::{
    MIL, PEN,
    pin::{self, PlacedPin},
    sheet::{Figure, Kind, Sheet},
};

/// How a symbol stands on the page.
#[derive(Clone, Copy)]
struct Stand {
    at: Point,
    turn: Turn,
    mirrored: bool,
    is_fitted: bool,
}

pub fn draw_unit(sheet: &mut Sheet, component: &Component, place: &UnitPlace, symbol: Option<&Symbol>) {
    let item = PageItem::Unit { component: component.id, unit: place.unit };
    let stand = Stand { at: place.at, turn: place.turn, mirrored: place.mirrored, is_fitted: component.fitted };
    let Some((symbol, unit)) = symbol.and_then(|symbol| Some((symbol, unit_of(symbol, place.unit)?))) else {
        return stand.draw_missing(sheet, &item, &component.reference);
    };
    let mut reference = component.reference.clone();
    if symbol.units.len() > 1 {
        reference.push_str(&if unit.name.is_empty() { letters(place.unit) } else { unit.name.clone() });
    }
    stand.draw(sheet, &item, unit);
    for (caption, words) in [(Caption::Value, &component.value), (Caption::Reference, &reference)] {
        let item = PageItem::Caption { caption, component: component.id, unit: place.unit };
        let kind = caption.of(Kind::References, Kind::Values);
        stand.write(sheet, kind, &item, place.caption(caption, symbol), words);
    }

    let frame = stand.frame();
    let pins = unit.pins.iter().map(|pin| {
        let item = PageItem::Pin { component: component.id, number: pin.number.clone() };
        PlacedPin::new(item, pin, &frame)
    });
    let pins: Vec<PlacedPin> = pins.collect();
    pin::draw(sheet, &pins, symbol.pin_labels, component.fitted);
    draw_uses(sheet, component, &pins);
    if !component.fitted {
        // KiCad counts the inner ends of the pins as parts of the body, because some symbols have no other.
        let inner_ends = pins.iter().filter(|pin| !pin.pin.hidden).map(|pin| Patch::disc(pin.root, 0));
        let texts = stand.texts(unit).flat_map(|(place, text)| place.patches(text));
        let body: Vec<Patch> = stand.lines(unit).into_iter().chain(texts).chain(inner_ends).collect();
        let pins: Vec<Patch> = pins.iter().flat_map(PlacedPin::lines).collect();
        sheet.put(Kind::UnfittedMarks, Some(&item), unfitted_mark(&body, &pins));
    }
}

/// The names of nets at the pins and the marks for unused ones. Pins at the same place share them.
fn draw_uses(sheet: &mut Sheet, component: &Component, pins: &[PlacedPin]) {
    let mut drawn = HashSet::new();
    for pin in pins {
        let net = match component.pins.get(&pin.pin.number) {
            Some(PinUse::Net { net, length }) => Some((net, *length)),
            Some(PinUse::Unused) => None,
            None => continue,
        };
        if drawn.insert((pin.outer, pin.outward, net)) {
            match net {
                Some((net, length)) => pin.draw_net(sheet, net, length),
                None => pin.draw_unused(sheet),
            }
        }
    }
}

pub fn draw_supply(sheet: &mut Sheet, supply: &Supply, symbol: Option<&Symbol>) {
    let item = PageItem::Supply(supply.id);
    let stand = Stand { at: supply.at, turn: supply.turn, mirrored: supply.mirrored, is_fitted: true };
    let Some((symbol, unit)) = symbol.and_then(|symbol| Some((symbol, symbol.units.first()?))) else {
        return stand.draw_missing(sheet, &item, supply.net.as_str());
    };
    stand.draw(sheet, &item, unit);
    // A mark such as PWR_FLAG names no net, so it shows its own name.
    let name = symbol.naming_pin().map_or(symbol.value.as_str(), |_| supply.net.as_str());
    stand.write(sheet, Kind::Values, &item, symbol.value_text, name);
    let frame = stand.frame();
    let pins: Vec<PlacedPin> = unit.pins.iter().map(|pin| PlacedPin::new(item.clone(), pin, &frame)).collect();
    pin::draw(sheet, &pins, symbol.pin_labels, true);
}

/// `number` counts from 1.
pub fn unit_of(symbol: &Symbol, number: u16) -> Option<&SymbolUnit> {
    symbol.units.get(usize::from(number).checked_sub(1)?)
}

/// A for the first unit, and AA after Z.
fn letters(mut unit: u16) -> String {
    let mut letters = Vec::new();
    while unit > 0 {
        letters.push(char::from(b'A' + ((unit - 1) % 26) as u8));
        unit = (unit - 1) / 26;
    }
    letters.iter().rev().collect()
}

impl Stand {
    fn frame(self) -> Frame {
        Frame::on_page(self.at, self.turn, self.mirrored)
    }

    fn placed(self, patches: &[Patch]) -> Vec<Patch> {
        let frame = self.frame();
        patches.iter().map(|patch| patch.placed(&frame)).collect()
    }

    /// Everything but the pins.
    fn draw(self, sheet: &mut Sheet, item: &PageItem, unit: &SymbolUnit) {
        let bodies = unit.drawings.iter().filter(|drawing| drawing.fill == SymbolFill::Body);
        let bodies: Vec<Patch> = bodies.flat_map(|drawing| drawing.shape.patches(Length::ZERO, true)).collect();
        sheet.put_for(self.is_fitted, Kind::Bodies, Figure::drawn(item, self.placed(&bodies)));
        sheet.put_for(self.is_fitted, Kind::Lines, Figure::drawn(item, self.lines(unit)));
        for (place, text) in self.texts(unit) {
            sheet.put_for(self.is_fitted, Kind::SymbolTexts, Figure::written(item, &place, text));
        }
    }

    fn lines(self, unit: &SymbolUnit) -> Vec<Patch> {
        let drawn = unit.drawings.iter().flat_map(|drawing| {
            let width = if drawing.width == Length::ZERO { PEN } else { drawing.width };
            drawing.shape.patches(width, drawing.fill == SymbolFill::Solid)
        });
        self.placed(&drawn.collect::<Vec<_>>())
    }

    fn texts(self, unit: &SymbolUnit) -> impl Iterator<Item = (TextPlace, &str)> {
        let shown = unit.texts.iter().filter(|text| !text.place.hidden);
        shown.map(move |text| (self.readable(text.place), text.text.as_str()))
    }

    fn write(self, sheet: &mut Sheet, kind: Kind, item: &PageItem, place: TextPlace, text: &str) {
        if !place.hidden {
            sheet.put_for(self.is_fitted, kind, Figure::written(item, &self.readable(place), text));
        }
    }

    fn readable(self, place: TextPlace) -> TextPlace {
        place.on_page(&self.frame(), self.turn).upright()
    }

    /// A box with a name, where the project lacks the symbol (A168). It has the size of KiCad's own stand-in.
    fn draw_missing(self, sheet: &mut Sheet, item: &PageItem, name: &str) {
        let corner = Point::nm(200 * MIL, 200 * MIL);
        let shape = Shape::Rectangle { from: -corner, to: corner };
        let place = TextPlace { at: Point::ORIGIN, angle: Angle::ZERO, style: TextStyle::PAGE, hidden: false };
        let stand_in = SymbolUnit {
            drawings: vec![SymbolDrawing { shape, width: Length::ZERO, fill: SymbolFill::Body }],
            texts: vec![SymbolText { text: name.into(), place }],
            ..SymbolUnit::default()
        };
        self.draw(sheet, item, &stand_in);
    }
}

/// KiCad's cross over a symbol. It reaches a little beyond the body, the more so the longer the pins are.
fn unfitted_mark(body: &[Patch], pins: &[Patch]) -> Vec<Patch> {
    let Some(body) = Bounds::around(body) else {
        return Vec::new();
    };
    let all = Bounds::around(pins).map_or(body, |pins| pins.and(body));
    let beyond_x = (body.min.x - all.min.x).max(all.max.x - body.max.x) as f64;
    let beyond_y = (body.min.y - all.min.y).max(all.max.y - body.max.y) as f64;
    let margin_x = (0.6 * beyond_x).max(0.3 * beyond_y);
    let margin_y = (0.6 * beyond_y).max(0.3 * margin_x);
    let margin = Point::nm(margin_x.round() as i64, margin_y.round() as i64);
    let [lower_left, lower_right, upper_right, upper_left] =
        Bounds { min: body.min - margin, max: body.max + margin }.corners();
    let line = |from: Point, to: Point| Patch::line(from, to, 3 * PEN.nm());
    vec![line(lower_left, upper_right), line(lower_right, upper_left)]
}
