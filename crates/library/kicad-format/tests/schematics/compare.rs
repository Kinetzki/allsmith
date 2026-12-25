//! Compares a schematic as KiCad and we have read it: which pins are connected, and what the nets are called.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use allsmith_electronics_model::{Component, Pin, PinKind};
use allsmith_kicad_format::KicadProject;

use super::{
    netlist::{KicadNet, KicadNetlist, PinName},
    parts,
};

#[derive(Debug, Default)]
pub struct Comparison {
    /// Those that KiCad's netlist has.
    pub pins: usize,
    /// Each with the pins and with both sides.
    pub differences: Vec<String>,
}

/// Everything that differs, in nets as well as in components.
pub fn differences(project: &KicadProject, kicad: &KicadNetlist) -> Vec<String> {
    let mut differences = compare(project, &kicad.nets).differences;
    differences.extend(other_names(project, &kicad.nets));
    let circuit = project.circuit.as_ref().expect("the project has a schematic");
    let footprint = |component: &Component| project.wanted.get(&component.id).map(ToString::to_string);
    differences.extend(parts::differences(circuit, &|item| footprint(item).unwrap_or_default(), &kicad.parts));
    differences
}

/// Our name for the net of each pin. One that nothing connects has none.
pub fn our_nets(project: &KicadProject) -> BTreeMap<PinName, String> {
    let circuit = project.circuit.as_ref().expect("the project has a schematic");
    let symbols = project.symbols.iter().map(|symbol| (symbol.id, Arc::new(symbol.clone()))).collect();
    let netlist = allsmith_netlister::nets(circuit, &symbols);
    let references: BTreeMap<_, _> = circuit.components.iter().map(|item| (item.id, &item.reference)).collect();
    let pins = netlist.nets().iter().flat_map(|net| net.pins.iter().map(move |pin| (net, pin)));
    pins.map(|(net, pin)| ((references[&pin.component].clone(), pin.number.clone()), net.name.to_string())).collect()
}

/// The pins of all units that stand on a page.
fn placed_pins(project: &KicadProject) -> Vec<(PinName, &Component, &Pin)> {
    let circuit = project.circuit.as_ref().expect("the project has a schematic");
    let symbols: BTreeMap<_, _> = project.symbols.iter().map(|symbol| (symbol.id, symbol)).collect();
    let mut placed = Vec::new();
    for component in &circuit.components {
        for place in &component.units {
            let pins = &symbols[&component.symbol].units[usize::from(place.unit) - 1].pins;
            let named = |pin: &'_ Pin| (component.reference.clone(), pin.number.clone());
            placed.extend(pins.iter().map(|pin| (named(pin), &**component, pin)));
        }
    }
    placed
}

/// `NETLIST_EXPORTER_XML::makeListOfNets` passes over the pins of symbols that are not on the board, and over those
/// whose reference begins with `#`.
fn is_listed(component: &Component) -> bool {
    component.presence.on_board && !component.reference.starts_with('#')
}

pub fn compare(project: &KicadProject, kicad: &[KicadNet]) -> Comparison {
    let ours = our_nets(project);
    let mut comparison = Comparison::default();

    let mut nets_of_pin: BTreeMap<&PinName, Vec<usize>> = BTreeMap::new();
    for (index, net) in kicad.iter().enumerate() {
        for pin in &net.pins {
            nets_of_pin.entry(pin).or_default().push(index);
        }
    }
    comparison.pins = nets_of_pin.len();
    let our_pins = placed_pins(project).into_iter().map(|(name, component, _)| (name, is_listed(component)));
    let our_pins: BTreeMap<_, _> = our_pins.collect();
    for pin in nets_of_pin.keys().filter(|pin| our_pins.get(**pin) != Some(&true)) {
        comparison.differences.push(format!("{} exists for KiCad, but not for us", shown(pin)));
    }
    for pin in our_pins.iter().filter(|(pin, is_listed)| **is_listed && !nets_of_pin.contains_key(pin)) {
        comparison.differences.push(format!("{} exists for us, but not for KiCad", shown(pin.0)));
    }

    // Our netlist has each number of a component once, while KiCad's can have it in several nets.
    let is_single = |pin: &PinName| nets_of_pin.get(pin).is_some_and(|nets| nets.len() == 1);
    for net in kicad {
        let mut parts: BTreeMap<Option<&String>, Vec<&PinName>> = BTreeMap::new();
        for pin in net.pins.iter().filter(|pin| is_single(pin)) {
            parts.entry(ours.get(pin)).or_default().push(pin);
        }
        let alone = parts.get(&None).map_or(0, Vec::len);
        if parts.len() > 1 || (alone > 1 && net.pins.len() > 1) {
            let parts: Vec<_> = parts.iter().map(|(name, pins)| format!("{name:?}: {}", list(pins))).collect();
            comparison.differences.push(format!("KiCad's net {} is in pieces for us: {}", net.name, parts.join("; ")));
        }
    }
    let mut by_name: BTreeMap<&String, BTreeMap<usize, Vec<&PinName>>> = BTreeMap::new();
    for (pin, name) in ours.iter().filter(|(pin, _)| is_single(pin)) {
        by_name.entry(name).or_default().entry(nets_of_pin[pin][0]).or_default().push(pin);
    }
    for (name, parts) in by_name.into_iter().filter(|(_, parts)| parts.len() > 1) {
        let parts: Vec<_> = parts.iter().map(|(net, pins)| format!("{}: {}", kicad[*net].name, list(pins))).collect();
        comparison.differences.push(format!("our net {name} is several for KiCad: {}", parts.join("; ")));
    }
    for (pin, nets) in nets_of_pin.iter().filter(|(_, nets)| nets.len() > 1) {
        let names: BTreeSet<_> = nets.iter().map(|net| &kicad[*net].name).collect();
        comparison.differences.push(format!("{} has several nets for KiCad: {names:?}", shown(pin)));
    }
    comparison
}

/// The nets that somebody named and that we call something else than KiCad does. Its names have the path of the sheet
/// in front, ours only do where several nets would otherwise be called the same (A153). And a hidden supply pin always
/// names its net for us (A121), while KiCad prefers a supply symbol or a global label.
pub fn other_names(project: &KicadProject, kicad: &[KicadNet]) -> Vec<String> {
    let ours = our_nets(project);
    let hidden = placed_pins(project).into_iter().filter(|(_, _, pin)| pin.hidden && pin.kind == PinKind::PowerInput);
    let hidden: BTreeMap<_, _> = hidden.map(|(name, _, pin)| (name, &pin.name)).collect();
    let plain = |name: &str| name.replace("{slash}", "/");
    let mut short_names: BTreeMap<String, usize> = BTreeMap::new();
    let is_named = |net: &&KicadNet| !net.name.starts_with("Net-(") && !net.name.starts_with("unconnected-(");
    let short = |net: &KicadNet| plain(net.name.rsplit('/').next().unwrap_or_default());
    kicad.iter().filter(is_named).for_each(|net| *short_names.entry(short(net)).or_default() += 1);
    let mut others = Vec::new();
    for net in kicad.iter().filter(is_named) {
        let short = short(net);
        let is_right = |name: &str| {
            name == short
                || (short_names[&short] > 1 && name == plain(net.name.trim_start_matches('/')))
                || net.pins.iter().any(|pin| hidden.get(pin).is_some_and(|pin| *pin == name))
        };
        let our_names: BTreeSet<_> = net.pins.iter().filter_map(|pin| ours.get(pin)).collect();
        for our_name in our_names.into_iter().filter(|name| !is_right(name)) {
            others.push(format!("KiCad's {} is {our_name} for us", net.name));
        }
    }
    others
}

fn shown((reference, number): &PinName) -> String {
    format!("{reference}-{number}")
}

fn list(pins: &[&PinName]) -> String {
    let some: Vec<_> = pins.iter().take(8).map(|pin| shown(pin)).collect();
    let more = if pins.len() > 8 { format!(" and {} more", pins.len() - 8) } else { String::new() };
    some.join(" ") + &more
}
