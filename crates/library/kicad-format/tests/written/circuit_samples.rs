//! Circuits that have much on them.

use std::sync::Arc;

use allsmith_electronics_model::{
    Angle, Circuit, CircuitId, Component, Horizontal, Label, LabelId, Length, LibraryRef, MarkId, Page, PageId,
    PageText, Pin, PinUse, Point, Presence, Size, Supply, SupplyId, Symbol, SymbolId, SymbolUnit, TextPlace, TextStyle,
    Turn, UnitPlace, Vertical, Wire, WireId,
    testing::{Sample, two_pins},
};

use super::everything::HOSTILE;

pub const TURNS: [Turn; 4] = [Turn::None, Turn::Quarter, Turn::Half, Turn::ThreeQuarters];

/// In hundredths of a millimetre.
fn at(x: i64, y: i64) -> Point {
    Point::um(10 * x, 10 * y)
}

pub fn wire(page: &mut Page, points: &[Point]) {
    let pieces = points.windows(2).map(|ends| Wire { id: WireId::new(), from: ends[0], to: ends[1] });
    page.wires.extend(pieces.map(Arc::new));
}

pub fn label(page: &mut Page, net: &str, at: Point, turn: Turn) {
    page.labels.push(Arc::new(Label { id: LabelId::new(), net: net.into(), at, turn }));
}

fn supply(sample: &mut Sample, net: &str, at: Point, turn: Turn, mirrored: bool) {
    let symbol = sample.symbol(net).id;
    let supply = Supply { id: SupplyId::new(), symbol, net: net.into(), at, turn, mirrored };
    sample.page().supplies.push(Arc::new(supply));
}

pub fn component<'s>(sample: &'s mut Sample, reference: &str) -> &'s mut Component {
    let found = sample.circuit.components.iter_mut().find(|component| component.reference == reference);
    Arc::make_mut(found.expect("the component is in the circuit"))
}

fn text(place: TextPlace, words: &str) -> Arc<PageText> {
    Arc::new(PageText { id: MarkId::new(), text: words.into(), place })
}

fn standing(at: Point, angle: Angle, horizontal: Horizontal, vertical: Vertical) -> TextPlace {
    let style = TextStyle { horizontal, vertical, italic: angle == Angle::ZERO, ..TextStyle::BOARD };
    TextPlace { at, angle, style, hidden: false }
}

/// Wires with corners, a dot, a crossing and names, supply symbols, and pins that stay open.
pub fn wired() -> Sample {
    let mut sample = Sample::new().with("R", &["R1", "R2"]).with("C", &["C1"]).with("MCU", &["U1"]);
    sample = sample.connect("SCL/2", &[("U1", "4")]).connect("GND", &[("U1", "2"), ("U1", "5")]);
    let page = sample.page();
    wire(page, &[at(2540, 10541), at(5080, 10541), at(7620, 10541)]);
    wire(page, &[at(2540, 9779), at(2540, 9017), at(7620, 9017), at(7620, 9779)]);
    label(page, "LOW", at(3810, 9017), Turn::Quarter);
    wire(page, &[at(6350, 11176), at(6350, 8509)]);
    label(page, "CROSS", at(6350, 11176), Turn::Quarter);
    label(page, "CROSS", at(6350, 8509), Turn::ThreeQuarters);
    let anchors = [
        (Horizontal::Left, Vertical::Top),
        (Horizontal::Center, Vertical::Center),
        (Horizontal::Right, Vertical::Bottom),
    ];
    for (index, turn) in TURNS.into_iter().enumerate() {
        let (horizontal, vertical) = anchors[index % anchors.len()];
        let place = standing(at(1270 * index as i64, 2540), turn.into(), horizontal, vertical);
        page.texts.push(text(place, ["${CURRENT_DATE}", "two\nlines", HOSTILE, "plain"][index]));
    }
    supply(&mut sample, "GND", at(5080, 9779), Turn::None, false);
    supply(&mut sample, "+3V3", at(10160, 10922), Turn::Half, true);
    let controller = component(&mut sample, "U1");
    controller.pins.insert("3".into(), PinUse::Unused);
    controller.value = "MCU 8/16".into();
    controller.fields = [
        ("Datasheet", "https://example.com/a?b=1"),
        ("Description", "a \"small\" one"),
        ("Tolerance", "~"),
        ("${A b}", " x "),
    ]
    .map(|(name, text)| (name.to_owned(), text.to_owned()))
    .into();
    component(&mut sample, "R2").presence = Presence { in_bill: false, in_placement: false, on_board: true };
    component(&mut sample, "C1").fitted = false;
    sample
}

/// A resistor in each of the eight ways it can stand, with a name at each pin, and with its texts in own places.
pub fn turned() -> Sample {
    let references: Vec<String> = (1..=8).map(|number| format!("R{number}")).collect();
    let mut sample = Sample::new().with("R", &references.iter().map(String::as_str).collect::<Vec<_>>());
    for (index, component) in sample.circuit.components.iter_mut().enumerate() {
        let component = Arc::make_mut(component);
        let unit = &mut component.units[0];
        (unit.turn, unit.mirrored) = (TURNS[index % 4], index >= 4);
        let place = standing(at(127, 254), Angle::from_degrees(90), Horizontal::Left, Vertical::Bottom);
        unit.reference_text = (index % 2 == 0).then_some(place);
        unit.value_text = (index % 3 == 0).then_some(TextPlace { hidden: true, ..place });
        for (pin, length) in [("1", 2540), ("2", 5080)] {
            let net = format!("N{index}_{pin}").as_str().into();
            component.pins.insert(pin.into(), PinUse::Net { net, length: Length::from_um(length) });
        }
    }
    sample
}

/// Two amplifiers with a supply in common, and a third unit with a name of its own.
fn several_units() -> Symbol {
    let base = two_pins("Dual / {amp}", "U");
    let own = |first: &str, second: &str, common: &str| {
        let mut unit = base.units[0].clone();
        unit.pins[0].number = first.into();
        unit.pins[1].number = second.into();
        let supply = Pin {
            number: common.into(),
            name: "V~{CC}/2".into(),
            at: at(508, 0),
            turn: Turn::Half,
            ..unit.pins[0].clone()
        };
        unit.pins.insert(0, supply);
        unit
    };
    let named = SymbolUnit { name: "Power (A)".into(), ..own("5", "6", "8") };
    Symbol { units: vec![own("1", "2", "8"), own("3", "4", "8"), named], ..base }
}

/// The names of the pages would become the same files. Units of one component stand on three of them.
pub fn several_pages() -> Sample {
    let mut sample = Sample::new();
    let symbol = Arc::new(several_units());
    let names =
        ["Amplifier: left/right", "Amplifier? left/right", "amplifier left right", "Amplifier: left/right", "CON"];
    let sizes = [(420, 297), (297, 210), (210, 297), (300, 100), (279, 215)];
    sample.circuit.pages = names
        .iter()
        .zip(sizes)
        .map(|(name, (width, height))| {
            let size = Size::new(Length::from_um(1000 * width), Length::from_um(1000 * height));
            Arc::new(Page { size, ..Page::new(PageId::new(), *name) })
        })
        .collect();
    sample.symbols.push(Arc::clone(&symbol));
    for (index, reference) in ["U1", "U2", "u.3?a"].iter().enumerate() {
        let mut dual = sample.component("R", reference);
        dual.symbol = symbol.id;
        dual.value = ["TL072", "", "~"][index].into();
        let place = |unit: u16, page: usize| UnitPlace {
            unit,
            page: sample.circuit.pages[page].id,
            at: at(2540 * (index as i64 + 1), 5080),
            ..dual.units[0]
        };
        dual.units = vec![place(3, 0), place(1, 1 + index), place(2, 1 + index % 2)];
        dual.units[2].at = at(12700, 2540 * (index as i64 + 1));
        dual.pins = [("1", "IN"), ("4", "V+")].map(|(pin, net)| (pin.to_owned(), PinUse::net(net.into()))).into();
        sample.circuit.components.push(Arc::new(dual));
    }
    sample
}

/// The same, with a net at the pins that share a number.
pub fn shared_pins() -> Sample {
    let mut sample = several_pages();
    for reference in ["U1", "U2", "u.3?a"] {
        component(&mut sample, reference).pins.insert("8".into(), PinUse::net("V+".into()));
    }
    sample
}

/// Ends of wires and pins that lie between the steps in which KiCad counts.
pub fn between_steps() -> Sample {
    let mut sample = Sample::new().with("R", &["R1", "R2", "R3"]);
    let places = [(20_000_040, 50_000_060), (30_000_060, 50_000_020), (25_000_050, 42_380_040)];
    for (component, (x, y)) in sample.circuit.components.iter_mut().zip(places) {
        Arc::make_mut(component).units[0].at = Point::nm(x, y);
    }
    let end = |index: usize, y: i64| Point::nm(places[index].0, places[index].1 + y);
    let page = sample.page();
    wire(page, &[end(0, 3_810_000), end(1, 3_810_000)]);
    // The upper pin of R3 ends in the middle of this one.
    wire(page, &[end(0, -3_810_000), end(1, -3_810_000)]);
    label(page, "MIDDLE", end(2, 3_810_000), Turn::Half);
    sample
}

/// Names that mean something else to KiCad.
pub fn hostile() -> Sample {
    named([HOSTILE, "${REFERENCE}", "D[0..7]", "{slash}", "unconnected-(R1-Pad1)", "a b"])
}

/// Names that look as if they did.
pub fn strange() -> Sample {
    named(["<b>\"'; DROP \\ 東京 \u{202e}", "%R 100%", "~{RESET/WR}", "/x/y", "Net-(R1-Pad1)", "a (b), c"])
}

/// Each name is that of a net, a value and a field.
fn named(names: [&str; 6]) -> Sample {
    let mut sample = Sample::new().with("R", &["R1", "R2", "R3"]);
    for (index, name) in names.into_iter().enumerate() {
        let component = component(&mut sample, ["R1", "R2", "R3"][index / 2]);
        component.pins.insert((index % 2 + 1).to_string(), PinUse::net(name.into()));
        component.value = name.into();
        component.fields.insert(name.into(), name.into());
    }
    let page = sample.page();
    page.name = HOSTILE.into();
    label(page, names[0], at(2540, 2540), Turn::None);
    sample
}

/// Every kind of part of a symbol, with names that have to be told from the format.
pub fn strange_symbol() -> Symbol {
    let base = several_units();
    Symbol {
        id: SymbolId::new(),
        name: format!("{HOSTILE} <1>:2|3"),
        source: Some(LibraryRef::new("Some library", "R/1")),
        prefix: "Ω?x".into(),
        value: HOSTILE.into(),
        description: "\"two\"\nlines \\n".into(),
        datasheet: "https://example.com/${X}".into(),
        footprint: Some(LibraryRef::new("Some library", "R_0603")),
        ..base
    }
}

/// A circuit with nothing in it.
pub fn empty() -> Circuit {
    let pages = vec![Arc::new(Page::new(PageId::new(), "Only page"))];
    Circuit { id: CircuitId::new(), name: "Empty".into(), pages, components: Vec::new(), accepted: Vec::new() }
}
