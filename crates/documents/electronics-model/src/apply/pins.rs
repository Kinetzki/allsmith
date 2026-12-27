use std::{collections::BTreeMap, sync::Arc};

use allsmith_ids::SymbolId;

use super::Renumbered;
use crate::{Circuit, Component, ComponentSimulation};

/// The circuit after the pins of a symbol have got other numbers: what is said about them goes along. None when nothing
/// is.
pub fn renumbered_circuit(circuit: &Circuit, symbol: SymbolId, renumbered: &Renumbered) -> Option<Circuit> {
    let mut changed = circuit.clone();
    for component in changed.components.iter_mut().filter(|component| component.symbol == symbol) {
        let new = with_numbers(component, renumbered);
        for setup in &mut changed.test_setups {
            setup.renumber_pins(&new.reference, |number| renumbered.get(number).map(String::as_str));
        }
        if new != **component {
            *component = Arc::new(new);
        }
    }
    (changed != *circuit).then_some(changed)
}

fn with_numbers(component: &Component, renumbered: &Renumbered) -> Component {
    let new = |number: &String| renumbered.get(number).unwrap_or(number).clone();
    let mut component = component.clone();
    component.pins = component.pins.into_iter().map(|(number, usage)| (new(&number), usage)).collect();
    if let Some(ComponentSimulation::Model { copies, .. }) = &mut component.simulation {
        copies.iter_mut().flat_map(BTreeMap::values_mut).for_each(|number| *number = new(number));
    }
    component
}
