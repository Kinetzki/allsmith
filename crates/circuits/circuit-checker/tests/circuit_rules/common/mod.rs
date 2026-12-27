//! Short ways to draw a circuit and to read what the check says about it.
#![allow(dead_code)]

use std::sync::Arc;

use allsmith_electronics_model::{testing::Sample, *};
use allsmith_electronics_state::{CircuitProblem, CircuitRule, CircuitState, PageItem, Severity};

/// In micrometres.
pub type At = (i64, i64);

/// What a case does to a circuit.
pub type Change<'a> = &'a dyn Fn(&mut Sample);

/// Number, name and kind of a pin.
pub type PinOf<'a> = (&'a str, &'a str, PinKind);

pub fn point((x, y): At) -> Point {
    Point::um(x, y)
}

/// The pins of each unit stand below each other, 2.54 mm apart, and wires come to them from the left.
pub fn add_part(sample: &mut Sample, name: &str, units: &[&[PinOf]]) {
    let mut symbol = testing::two_pins(name, "U");
    let template = symbol.units[0].pins[0].clone();
    let units = units.iter().map(|pins| {
        let pins = pins.iter().zip(0..).map(|((number, name, kind), row)| Pin {
            number: (*number).into(),
            name: (*name).into(),
            kind: *kind,
            at: Point::um(0, -2_540 * row),
            turn: Turn::None,
            ..template.clone()
        });
        SymbolUnit { pins: pins.collect(), ..SymbolUnit::default() }
    });
    symbol.units = units.collect();
    sample.symbols.push(Arc::new(symbol));
}

/// A sample with one component for each reference, whose symbol has these pins.
pub fn parts(parts: &[(&str, &[PinOf])]) -> Sample {
    let mut sample = Sample::new();
    for (reference, pins) in parts {
        add_part(&mut sample, reference, &[pins]);
        sample = sample.with(reference, &[reference]);
    }
    sample
}

pub fn change_symbol(sample: &mut Sample, name: &str, change: impl FnOnce(&mut Symbol)) {
    let symbol = sample.symbols.iter_mut().find(|symbol| symbol.name == name).expect("the sample has this symbol");
    change(Arc::make_mut(symbol));
}

/// Like PWR_FLAG: a power output that names no net.
pub fn add_flag(sample: &mut Sample) {
    let mut flag = testing::supply("PWR_FLAG");
    flag.units[0].pins[0].kind = PinKind::PowerOutput;
    sample.symbols.push(Arc::new(flag));
}

pub fn draw(sample: &mut Sample, wires: &[(At, At)]) {
    let wires = wires.iter().map(|(from, to)| Wire { id: WireId::new(), from: point(*from), to: point(*to) });
    sample.page().wires.extend(wires.map(Arc::new));
}

pub fn label(sample: &mut Sample, net: &str, at: At) {
    let label = Label { id: LabelId::new(), net: net.into(), at: point(at), turn: Turn::None };
    sample.page().labels.push(Arc::new(label));
}

/// The name of the symbol is that of the net.
pub fn supply(sample: &mut Sample, name: &str, at: At) {
    let symbol = sample.symbol(name).id;
    let (id, turn) = (SupplyId::new(), Turn::None);
    sample.page().supplies.push(Arc::new(Supply {
        id,
        symbol,
        net: name.into(),
        at: point(at),
        turn,
        mirrored: false,
    }));
}

pub fn component<'a>(sample: &'a mut Sample, reference: &str) -> &'a mut Component {
    let mut components = sample.circuit.components.iter_mut();
    Arc::make_mut(components.find(|component| component.reference == reference).expect("the component is there"))
}

pub fn unused(sample: &mut Sample, pins: &[(&str, &str)]) {
    for (reference, number) in pins {
        component(sample, reference).pins.insert((*number).into(), PinUse::Unused);
    }
}

/// Where the pin ends.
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

pub fn state(sample: &Sample) -> CircuitState {
    let symbols = sample.symbols.iter().map(|symbol| (symbol.id, Arc::clone(symbol))).collect();
    let netlist = allsmith_netlister::nets(&sample.circuit, &symbols);
    let circuit = Arc::new(sample.circuit.clone());
    let simulation_models = sample.simulation_models.iter().map(|model| (model.id, Arc::clone(model))).collect();
    CircuitState { circuit, symbols, footprints: None, simulation_models, netlist, problems: Vec::new() }
}

/// As if the circuit had a board.
pub fn with_board(sample: &Sample) -> CircuitState {
    let footprints = sample.footprints.iter().map(|footprint| (footprint.id, Arc::clone(footprint)));
    CircuitState { footprints: Some(footprints.collect()), ..state(sample) }
}

pub fn check(sample: &Sample) -> Vec<CircuitProblem> {
    allsmith_circuit_checker::check(&state(sample))
}

/// Of these rules, each as `error: text`.
pub fn texts(sample: &Sample, rules: &[CircuitRule]) -> Vec<String> {
    let of_rules = check(sample).into_iter().filter(|problem| rules.contains(&problem.rule));
    of_rules.map(|problem| format!("{}: {}", severity(&problem), problem.text)).collect()
}

/// All of them, each as `error pin_not_connected`.
pub fn rules(sample: &Sample) -> Vec<String> {
    check(sample).iter().map(|problem| format!("{} {}", severity(problem), problem.rule.key())).collect()
}

fn severity(problem: &CircuitProblem) -> &'static str {
    match problem.severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
    }
}

/// Of these rules, the items and the place of each in micrometres.
pub fn places(sample: &Sample, rules: &[CircuitRule]) -> Vec<(Vec<String>, At)> {
    let page = sample.circuit.pages[0].id;
    let of_rules = check(sample).into_iter().filter(|problem| rules.contains(&problem.rule));
    let places = of_rules.map(|problem| {
        assert_eq!(problem.page, Some(page), "{}", problem.text);
        let items = problem.items.iter().map(|item| called(sample, item)).collect();
        (items, (problem.at.x / 1000, problem.at.y / 1000))
    });
    places.collect()
}

/// Such as `U1.3`, `U1:2` for its second unit, `SDA`, `the symbol GND` or `wire 0`.
pub fn called(sample: &Sample, item: &PageItem) -> String {
    let reference = |id: ComponentId| &sample.circuit.component(id).expect("the component is there").reference;
    let mut pages = sample.circuit.pages.iter();
    let name = match item {
        PageItem::Pin { component, number } => Some(format!("{}.{number}", reference(*component))),
        PageItem::Unit { component, unit } => Some(format!("{}:{unit}", reference(*component))),
        PageItem::Supply(id) => pages.find_map(|page| {
            let supply = page.supplies.iter().find(|supply| supply.id == *id)?;
            Some(format!("the symbol {}", supply.net))
        }),
        PageItem::Label(id) => pages.find_map(|page| {
            let label = page.labels.iter().find(|label| label.id == *id)?;
            Some(label.net.to_string())
        }),
        PageItem::Wire(id) => pages.find_map(|page| {
            let index = page.wires.iter().position(|wire| wire.id == *id)?;
            Some(format!("wire {index}"))
        }),
        PageItem::Caption { .. } | PageItem::Text(_) => None,
    };
    name.expect("the item is in the circuit")
}
