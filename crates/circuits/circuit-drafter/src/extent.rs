//! How much room things take on a page.

use allsmith_electronics_model::{
    Bounds, Component, Frame, Label, Pin, PinUse, Point, Supply, Symbol, TextPlace, TextStyle, Turn,
};
use allsmith_electronics_state::Netlist;

use crate::{pins::unit_of, sheet::GRID};

/// To either side of a pin and its wire, where its number and the name of its net are written.
const BESIDE: i64 = 2 * GRID;
/// Of the wire that comes with a name.
const SHORT_WIRE: i64 = 2 * GRID;
const USUAL_NAME: i64 = 6 * GRID;
/// From the middle of the box that stands for a missing symbol (A168).
const STAND_IN: i64 = 4 * GRID;

/// A unit with room for a name at each of its pins, unless something else connects them.
pub fn of_unit(component: &Component, symbol: Option<&Symbol>, unit: u16, frame: &Frame, nets: &Netlist) -> Bounds {
    let mut reference = component.reference.clone();
    if symbol.is_some_and(|symbol| symbol.units.len() > 1) {
        // Any letter will do: the one of the unit is about as wide.
        reference.push('A');
    }
    let place = component.units.iter().find(|place| place.unit == unit);
    let reference = (place.and_then(|place| place.reference_text), &*reference);
    let value = (place.and_then(|place| place.value_text), &*component.value);
    of_symbol(symbol, unit, frame, [reference, value], |pin| match component.pins.get(&pin.number) {
        Some(PinUse::Net { net, length }) => length.nm() + width(net.as_str()).max(USUAL_NAME),
        Some(PinUse::Unused) => 0,
        None if pin.hidden || !pin.connects() => 0,
        None if nets.net_at(component.id, &pin.number).is_some() => 0,
        None => SHORT_WIRE + USUAL_NAME,
    })
}

pub fn of_supply(supply: &Supply, symbol: Option<&Symbol>) -> Bounds {
    of_symbol(symbol, 1, &supply.frame(), [(None, ""), (None, supply.net.as_str())], |_| 0)
}

pub fn of_label(label: &Label) -> Bounds {
    strip(&Frame::new(label.at, label.turn.into()), 0, width(label.net.as_str()))
}

/// None if it is not shown.
pub fn of_text(place: &TextPlace, text: &str, frame: &Frame) -> Option<Bounds> {
    if place.hidden {
        return None;
    }
    let bounds = Bounds::around(&place.patches(text))?;
    Bounds::of(bounds.corners().map(|corner| frame.point(corner)))
}

/// `marks` are its reference and its value, each with the place that takes the place of the symbol's own. `room` is the
/// length to leave free in front of a pin.
fn of_symbol(
    symbol: Option<&Symbol>,
    unit: u16,
    frame: &Frame,
    marks: [(Option<TextPlace>, &str); 2],
    room: impl Fn(&Pin) -> i64,
) -> Bounds {
    let here = Bounds { min: frame.origin(), max: frame.origin() };
    let Some((symbol, unit)) = symbol.and_then(|symbol| Some((symbol, unit_of(symbol, unit)?))) else {
        return here.grown(STAND_IN);
    };
    let drawings = unit.drawings.iter().filter_map(|drawing| {
        let path = drawing.shape.path().into_iter().map(|point| frame.point(point));
        Some(Bounds::of(path)?.grown(drawing.width.nm() / 2))
    });
    let pins = unit.pins.iter().map(|pin| {
        let outward = Frame::new(pin.at, (pin.turn + Turn::Half).into());
        strip(&frame.then(&outward), -pin.length.nm(), room(pin))
    });
    let marks = [symbol.reference_text, symbol.value_text].into_iter().zip(marks);
    let marks = marks.map(|(own, (moved, text))| (moved.unwrap_or(own), text));
    let texts = unit.texts.iter().map(|text| (text.place, text.text.as_str())).chain(marks);
    let texts = texts.filter_map(|(place, text)| of_text(&place, text, frame));
    drawings.chain(pins).chain(texts).fold(here, Bounds::and)
}

/// Along the x axis of the frame, wide enough for the texts beside it.
fn strip(frame: &Frame, from: i64, to: i64) -> Bounds {
    let (a, b) = (frame.point(Point::nm(from, -BESIDE)), frame.point(Point::nm(to, BESIDE)));
    Bounds { min: a, max: a }.and(Bounds { min: b, max: b })
}

/// Of a name as it is written on a page.
fn width(name: &str) -> i64 {
    Bounds::around(&TextStyle::PAGE.patches(name)).map_or(0, |bounds| bounds.width())
}
