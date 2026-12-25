//! Short ways to draw on a page and to read a netlist.
#![allow(dead_code)]

use std::sync::Arc;

use allsmith_electronics_model::{testing::Sample, *};
use allsmith_electronics_state::Netlist;

/// In micrometres.
pub type At = (i64, i64);

pub fn point((x, y): At) -> Point {
    Point::um(x, y)
}

pub fn draw(page: &mut Page, wires: &[(At, At)]) {
    let wires = wires.iter().map(|(from, to)| Wire { id: WireId::new(), from: point(*from), to: point(*to) });
    page.wires.extend(wires.map(Arc::new));
}

pub fn label(page: &mut Page, net: &str, at: At) {
    page.labels.push(Arc::new(Label { id: LabelId::new(), net: net.into(), at: point(at), turn: Turn::None }));
}

pub fn supply(page: &mut Page, symbol: SymbolId, net: &str, at: At) {
    page.supplies.push(Arc::new(Supply {
        id: SupplyId::new(),
        symbol,
        net: net.into(),
        at: point(at),
        turn: Turn::None,
        mirrored: false,
    }));
}

pub fn component<'a>(sample: &'a mut Sample, reference: &str) -> &'a mut Component {
    let mut components = sample.circuit.components.iter_mut();
    Arc::make_mut(components.find(|component| component.reference == reference).expect("the component is there"))
}

pub fn end_of(sample: &Sample, reference: &str, number: &str) -> At {
    let component = sample.circuit.by_reference(reference).expect("the component is there");
    let symbol = sample.catalog().symbol(component.symbol).expect("the symbol is there");
    let ends = component.units.iter().flat_map(|place| {
        let pins = &symbol.units[usize::from(place.unit) - 1].pins;
        pins.iter().filter(|pin| pin.number == number).map(|pin| place.frame().point(pin.at))
    });
    let end = ends.last().expect("the pin stands on a page");
    (end.x / 1000, end.y / 1000)
}

/// Two pins like those of a resistor, and whatever else is needed.
pub fn add_symbol(sample: &mut Sample, name: &str, change: impl FnOnce(&mut Symbol)) {
    let mut symbol = testing::two_pins(name, "U");
    change(&mut symbol);
    sample.symbols.push(Arc::new(symbol));
}

pub fn nets(sample: &Sample) -> Netlist {
    let symbols = sample.symbols.iter().map(|symbol| (symbol.id, Arc::clone(symbol))).collect();
    allsmith_netlister::nets(&sample.circuit, &symbols)
}

/// Each net as `SDA: R1.1 U1.3`.
pub fn listed(sample: &Sample) -> Vec<String> {
    lines(sample, &nets(sample))
}

pub fn lines(sample: &Sample, netlist: &Netlist) -> Vec<String> {
    let line = |net: &allsmith_electronics_state::Net| {
        let pins = net.pins.iter().map(|pin| {
            let component = sample.circuit.component(pin.component).expect("the component is in the circuit");
            format!(" {}.{}", component.reference, pin.number)
        });
        format!("{}:{}", net.name, pins.collect::<String>())
    };
    netlist.nets().iter().map(line).collect()
}
