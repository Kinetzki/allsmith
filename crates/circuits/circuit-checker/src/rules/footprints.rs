use std::collections::{HashMap, HashSet};

use allsmith_electronics_model::{Footprint, Symbol};
use allsmith_electronics_state::{CircuitRule, PageItem};

use crate::{
    findings::{Finding, Findings},
    survey::{Survey, place_of_component},
    words,
};

/// Once the circuit has a board: components that belong on it but have no footprint, or one that lacks pads.
pub fn check(survey: &Survey, findings: &mut Findings) {
    let state = survey.state;
    let Some(footprints) = &state.footprints else { return };
    // Most components share both with others.
    let mut known = HashMap::new();
    for component in state.circuit.components.iter().filter(|component| component.presence.on_board) {
        let Some(symbol) = state.symbol_of(component) else { continue };
        let Some(id) = component.footprint else {
            let unit = component.units.first().map_or(1, |place| place.unit);
            findings.error(CircuitRule::NoFootprint, || Finding {
                items: vec![PageItem::Unit { component: component.id, unit }],
                place: place_of_component(component),
                text: format!("{} has no footprint", words::component(component)),
            });
            continue;
        };
        let Some(footprint) = footprints.get(&id) else { continue };
        let numbers = known.entry((component.symbol, id)).or_insert_with(|| without_pad(symbol, footprint));
        if numbers.is_empty() {
            continue;
        }
        findings.error(CircuitRule::PinWithoutPad, || {
            let pin = |number: &&str| PageItem::Pin { component: component.id, number: (*number).to_owned() };
            let pins = if numbers.len() == 1 { "pin" } else { "the pins" };
            let (footprint, name) = (words::short(&footprint.name), words::component(component));
            Finding {
                items: numbers.iter().map(pin).collect(),
                place: place_of_component(component),
                text: format!("the footprint {footprint} of {name} has no pad for {pins} {}", words::list(numbers)),
            }
        });
    }
}

/// The numbers that no pad has, `9` before `10`. A pin that must stay open needs none, and many symbols of KiCad have
/// such pins without a pad.
fn without_pad<'a>(symbol: &'a Symbol, footprint: &Footprint) -> Vec<&'a str> {
    let pads: HashSet<&str> = footprint.pads.iter().map(|pad| pad.number.as_str()).collect();
    let numbers = symbol.pins().filter(|pin| pin.connects()).map(|pin| pin.number.as_str());
    let mut missing: Vec<_> = numbers.filter(|number| !pads.contains(number)).collect();
    missing.sort_unstable_by_key(|number| (number.len(), *number));
    missing.dedup();
    missing
}
