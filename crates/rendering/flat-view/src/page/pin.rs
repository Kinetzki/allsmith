//! Draws pins as KiCad shows them on the screen.

use std::collections::HashMap;

use allsmith_electronics_model::{
    Angle, Frame, Horizontal, Length, NetName, Patch, Pin, PinKind, PinLabels, PinShape, Point, Shape, TextPlace,
    TextStyle, Turn,
};
use allsmith_electronics_state::PageItem;

use super::{
    MIL, PEN,
    numbers::numbers,
    sheet::{Figure, Kind, Sheet},
    text::net_name,
};

const BUBBLE_RADIUS: i64 = 25 * MIL;
const CLOCK_SIZE: i64 = 25 * MIL;
const LOW_SIZE: i64 = 50 * MIL;
const NOT_CONNECTED_SIZE: i64 = 15 * MIL;
const UNUSED_SIZE: i64 = 24 * MIL;
/// From a pin to the middle of a text beside it.
pub const TEXT_DISTANCE: i64 = 39 * MIL;

/// A pin where it stands on the page.
pub struct PlacedPin<'a> {
    pub item: PageItem,
    pub pin: &'a Pin,
    /// Where wires connect.
    pub outer: Point,
    /// Where the pin meets the body.
    pub root: Point,
    /// From the root to the outer end.
    pub outward: Turn,
    /// Which side of the pin it is on the page where the symbol itself has its texts.
    pub side_in_symbol: Turn,
}

/// Draws pins, but not what they are connected to. Pins at the same place that look the same are drawn as one with
/// several numbers (A191).
pub fn draw(sheet: &mut Sheet, pins: &[PlacedPin], labels: PinLabels, is_fitted: bool) {
    for stack in stacks(pins) {
        let [first, ..] = stack.as_slice() else { continue };
        let mut put = |kind, figure| sheet.put_for(is_fitted, kind, figure);
        put(Kind::Pins, Figure::drawn(&first.item, first.lines()));
        let has_name = labels.names && !first.pin.name.is_empty();
        let has_name_beside = has_name && labels.name_offset == Length::ZERO;
        if has_name {
            let place = match has_name_beside {
                true => first.text_beside(first.side(), TEXT_DISTANCE),
                false => first.text_inside(labels.name_offset),
            };
            put(Kind::PinNames, Figure::written(&first.item, &place, &first.pin.name));
        }
        if labels.numbers {
            numbers(&stack, has_name_beside).into_iter().for_each(|number| put(Kind::PinNumbers, number));
        }
    }
}

/// In the order of their first pins. Hidden pins are left out.
fn stacks<'p, 'a>(pins: &'p [PlacedPin<'a>]) -> Vec<Vec<&'p PlacedPin<'a>>> {
    let mut stacks: Vec<Vec<_>> = Vec::new();
    let mut known = HashMap::new();
    for placed in pins.iter().filter(|placed| !placed.pin.hidden) {
        let Pin { name, shape, at, turn, length, kind, .. } = placed.pin;
        let looks = (at, turn, length, shape, name, *kind == PinKind::NotConnected);
        let index = *known.entry(looks).or_insert(stacks.len());
        match stacks.get_mut(index) {
            Some(stack) => stack.push(placed),
            None => stacks.push(vec![placed]),
        }
    }
    stacks
}

impl<'a> PlacedPin<'a> {
    pub fn new(item: PageItem, pin: &'a Pin, frame: &Frame) -> Self {
        let on_page = |turn: Turn| match frame.vector(Angle::from(turn).direction()) {
            [x, _] if x > 0.5 => Turn::None,
            [x, _] if x < -0.5 => Turn::Half,
            [_, y] if y > 0.0 => Turn::Quarter,
            _ => Turn::ThreeQuarters,
        };
        let outer = frame.point(pin.at);
        let outward = on_page(pin.turn + Turn::Half);
        let root = outer - along(outward, pin.length.nm());
        Self { item, pin, outer, root, outward, side_in_symbol: on_page(side_of_texts(pin.turn)) }
    }

    /// The line of the pin and the marks of its shape.
    pub fn lines(&self) -> Vec<Patch> {
        if self.pin.hidden {
            return Vec::new();
        }
        let mut lines = Vec::new();
        let mut line = |from: Point, to: Point| {
            if from != to {
                lines.push(Patch::line(from, to, PEN.nm()));
            }
        };
        let at = |outward: i64, beside: i64| self.root + along(self.outward, outward) + along(self.side(), beside);
        if self.pin.kind == PinKind::NotConnected {
            line(self.root, self.outer);
            lines.extend(cross(self.outer, NOT_CONNECTED_SIZE));
            return lines;
        }
        use PinShape::*;
        let shape = self.pin.shape;
        let has_bubble = matches!(shape, Inverted | InvertedClock);
        line(if has_bubble { at(2 * BUBBLE_RADIUS, 0) } else { self.root }, self.outer);
        if matches!(shape, Clock | InvertedClock | ClockLow | EdgeClockHigh) {
            line(at(0, CLOCK_SIZE), at(-CLOCK_SIZE, 0));
            line(at(-CLOCK_SIZE, 0), at(0, -CLOCK_SIZE));
        }
        if matches!(shape, InputLow | ClockLow | EdgeClockHigh) {
            line(at(LOW_SIZE, 0), at(LOW_SIZE, LOW_SIZE));
            line(at(LOW_SIZE, LOW_SIZE), self.root);
        }
        if shape == OutputLow {
            line(at(0, LOW_SIZE), at(LOW_SIZE, 0));
        }
        if shape == NonLogic {
            lines.extend(cross(self.root, BUBBLE_RADIUS));
        }
        if has_bubble {
            let bubble = Shape::Circle { center: at(BUBBLE_RADIUS, 0), radius: Length::from_nm(BUBBLE_RADIUS) };
            lines.extend(bubble.patches(PEN, false));
        }
        lines
    }

    /// The name of a net at the end of a short wire.
    pub fn draw_net(&self, sheet: &mut Sheet, net: &NetName, length: Length) {
        let end = self.outer + along(self.outward, length.nm());
        if end != self.outer {
            sheet.put(Kind::PinWires, Some(&self.item), vec![Patch::line(self.outer, end, PEN.nm())]);
        }
        sheet.write(Kind::PinNets, &self.item, &net_name(end, self.outward), net.as_str());
    }

    pub fn draw_unused(&self, sheet: &mut Sheet) {
        sheet.put(Kind::UnusedPins, Some(&self.item), cross(self.outer, UNUSED_SIZE).to_vec());
    }

    /// The side of the pin on which its texts and flags stand.
    pub fn side(&self) -> Turn {
        side_of_texts(self.outward)
    }

    /// Its middle stands on this side of the pin.
    pub fn text_beside(&self, side: Turn, distance: i64) -> TextPlace {
        let middle = Point::nm((self.root.x + self.outer.x) / 2, (self.root.y + self.outer.y) / 2);
        self.text(middle + along(side, distance), Horizontal::Center)
    }

    fn text_inside(&self, offset: Length) -> TextPlace {
        let horizontal = match self.outward {
            Turn::Half | Turn::ThreeQuarters => Horizontal::Left,
            Turn::None | Turn::Quarter => Horizontal::Right,
        };
        self.text(self.root - along(self.outward, offset.nm()), horizontal)
    }

    fn text(&self, at: Point, horizontal: Horizontal) -> TextPlace {
        let angle = if is_level(self.outward) { Angle::ZERO } else { Angle::from_degrees(90) };
        TextPlace { at, angle, style: TextStyle { horizontal, ..TextStyle::PAGE }, hidden: false }
    }
}

fn is_level(turn: Turn) -> bool {
    matches!(turn, Turn::None | Turn::Half)
}

/// Above a level pin and to the left of an upright one.
fn side_of_texts(pin: Turn) -> Turn {
    if is_level(pin) { Turn::Quarter } else { Turn::Half }
}

fn along(turn: Turn, distance: i64) -> Point {
    match turn {
        Turn::None => Point::nm(distance, 0),
        Turn::Quarter => Point::nm(0, distance),
        Turn::Half => Point::nm(-distance, 0),
        Turn::ThreeQuarters => Point::nm(0, -distance),
    }
}

fn cross(middle: Point, size: i64) -> [Patch; 2] {
    let line = |x: i64, y: i64| Patch::line(middle - Point::nm(x, y), middle + Point::nm(x, y), PEN.nm());
    [line(size, size), line(size, -size)]
}
