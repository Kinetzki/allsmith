//! A box with the pins around it.

use allsmith_electronics_model::{
    Angle, Bounds, Horizontal, Length, LibraryRef, Pin, PinKind, PinLabels, PinShape, Point, Presence, Shape, Symbol,
    SymbolDrawing, SymbolFill, SymbolId, SymbolKind, SymbolUnit, TextPlace, TextStyle, Turn,
};

use crate::described::{DescribedPart, DescribedPin, PinSide};

/// Between neighbouring pins, and as long as each of them.
const PITCH: i64 = 2_540_000;
const LINE: Length = Length::from_um(254);

#[derive(Default)]
struct Sides<'a> {
    left: Vec<&'a DescribedPin>,
    right: Vec<&'a DescribedPin>,
    top: Vec<&'a DescribedPin>,
    bottom: Vec<&'a DescribedPin>,
}

impl<'a> Sides<'a> {
    fn of(pins: &'a [DescribedPin]) -> Self {
        let mut sides = Self::default();
        let (known, open): (Vec<_>, Vec<_>) =
            pins.iter().map(|pin| (pin, pin.side.or_else(|| usual_side(pin)))).partition(|(_, side)| side.is_some());
        for (pin, side) in known {
            match side {
                Some(PinSide::Left) | None => sides.left.push(pin),
                Some(PinSide::Right) => sides.right.push(pin),
                Some(PinSide::Top) => sides.top.push(pin),
                Some(PinSide::Bottom) => sides.bottom.push(pin),
            }
        }
        for (pin, _) in open {
            let shorter = if sides.right.len() < sides.left.len() { &mut sides.right } else { &mut sides.left };
            shorter.push(pin);
        }
        sides
    }
}

/// None for the pins that can stand wherever there is room.
fn usual_side(pin: &DescribedPin) -> Option<PinSide> {
    match pin.kind {
        PinKind::Input => Some(PinSide::Left),
        PinKind::Output | PinKind::TriState | PinKind::OpenCollector | PinKind::OpenEmitter | PinKind::PowerOutput => {
            Some(PinSide::Right)
        }
        PinKind::PowerInput if is_ground(&pin.name) => Some(PinSide::Bottom),
        PinKind::PowerInput => Some(PinSide::Top),
        PinKind::Bidirectional | PinKind::Passive | PinKind::Free | PinKind::Unspecified | PinKind::NotConnected => {
            None
        }
    }
}

fn is_ground(name: &str) -> bool {
    let name = name.to_uppercase();
    name.contains("GND") || name.starts_with("VSS") || name.starts_with("VEE") || name == "V-" || name == "EP"
}

pub fn of(part: &DescribedPart, source: &LibraryRef) -> Symbol {
    let sides = Sides::of(&part.pins);
    let labels = PinLabels::default();
    let inside = |pins: &[&DescribedPin]| match pins.iter().map(|pin| width(&pin.name)).max() {
        Some(widest) if widest > 0 => widest + labels.name_offset.nm(),
        _ => 0,
    };
    let across = sides.top.len().max(sides.bottom.len()) as i64;
    let names = inside(&sides.left) + inside(&sides.right) + PITCH;
    let half = whole_steps(names.max((across + 1) * PITCH) / 2);

    let rows = sides.left.len().max(sides.right.len()).max(1) as i64;
    let first = (rows - 1) / 2 * PITCH;
    let strip = |pins: &[&DescribedPin]| whole_steps(inside(pins) + PITCH / 2);
    let top = first + strip(&sides.top);
    let bottom = first - (rows - 1) * PITCH - strip(&sides.bottom);

    let row = |index: usize| first - index as i64 * PITCH;
    let column = |index: usize, count: usize| (index as i64 - (count as i64 - 1) / 2) * PITCH;
    let mut pins = Vec::with_capacity(part.pins.len());
    let mut add = |list: &[&DescribedPin], turn: Turn, at: &dyn Fn(usize) -> Point| {
        pins.extend(list.iter().enumerate().map(|(index, described)| pin(described, at(index), turn)));
    };
    add(&sides.left, Turn::None, &|index| Point::nm(-half - PITCH, row(index)));
    add(&sides.right, Turn::Half, &|index| Point::nm(half + PITCH, row(index)));
    add(&sides.top, Turn::ThreeQuarters, &|index| Point::nm(column(index, sides.top.len()), top + PITCH));
    add(&sides.bottom, Turn::Quarter, &|index| Point::nm(column(index, sides.bottom.len()), bottom - PITCH));

    // Beside the pins on top, where the names of their nets do not reach.
    let texts = match sides.top.len() {
        0 => -half,
        count => column(count - 1, count) + PITCH / 2,
    };
    let above = |y: i64| TextPlace {
        at: Point::nm(texts, top + y),
        angle: Angle::ZERO,
        style: TextStyle { horizontal: Horizontal::Left, ..TextStyle::PAGE },
        hidden: false,
    };
    let body = Shape::Rectangle { from: Point::nm(-half, bottom), to: Point::nm(half, top) };
    Symbol {
        id: SymbolId::new(),
        name: source.name.clone(),
        source: Some(source.clone()),
        kind: SymbolKind::Part,
        prefix: part.prefix.trim().to_owned(),
        value: source.name.clone(),
        description: part.description.clone(),
        datasheet: part.datasheet.clone(),
        footprint: Some(source.clone()),
        presence: Presence::default(),
        pin_labels: labels,
        reference_text: above(PITCH + PITCH / 2),
        value_text: above(PITCH / 2),
        units: vec![SymbolUnit {
            pins,
            drawings: vec![SymbolDrawing { shape: body, width: LINE, fill: SymbolFill::Body }],
            ..SymbolUnit::default()
        }],
    }
}

fn pin(described: &DescribedPin, at: Point, turn: Turn) -> Pin {
    Pin {
        number: described.number.clone(),
        name: described.name.clone(),
        kind: described.kind,
        shape: PinShape::Line,
        at,
        turn,
        length: Length::from_nm(PITCH),
        hidden: false,
    }
}

fn width(name: &str) -> i64 {
    Bounds::around(&TextStyle::PAGE.patches(name)).map_or(0, |bounds| bounds.width())
}

/// So that the ends of the pins lie on the grid.
fn whole_steps(length: i64) -> i64 {
    (length + PITCH - 1) / PITCH * PITCH
}
