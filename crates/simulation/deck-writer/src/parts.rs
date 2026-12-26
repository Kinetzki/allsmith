//! What each component is to the simulation.

use std::collections::BTreeSet;

use allsmith_electronics_model::{Component, ComponentId, Passive, Symbol};
use allsmith_electronics_state::{CircuitState, Net, NetPin};
use allsmith_simulation_state::{LeftOut, WhyLeftOut};

/// Connectors, test points, mounting holes and marks for the assembly (A305).
const NOTHING_INSIDE: [&str; 6] = ["J", "P", "TP", "H", "MH", "FID"];

/// A component that needs no model.
pub struct Element {
    pub component: ComponentId,
    pub reference: String,
    pub kind: Passive,
    pub value: f64,
    /// Their numbers.
    pins: [String; 2],
}

impl Element {
    /// Each with a name such as `R1.1`.
    pub fn pins(&self) -> [(String, NetPin); 2] {
        self.pins.each_ref().map(|number| {
            (format!("{}.{number}", self.reference), NetPin { component: self.component, number: number.clone() })
        })
    }
}

#[derive(Default)]
pub struct Parts {
    /// In the order of the circuit.
    pub elements: Vec<Element>,
    pub left_out: Vec<LeftOut>,
    pub nothing_to_simulate: usize,
}

enum Role {
    Element { kind: Passive, value: f64, pins: [String; 2] },
    LeftOut(WhyLeftOut),
    Nothing,
}

impl Parts {
    pub fn new(state: &CircuitState) -> Self {
        let mut parts = Self::default();
        for component in &state.circuit.components {
            let reference = component.reference.clone();
            match role(component, state.symbol_of(component).map(|symbol| &**symbol)) {
                Role::Element { kind, value, pins } => {
                    parts.elements.push(Element { component: component.id, reference, kind, value, pins });
                }
                Role::LeftOut(reason) => {
                    let touches = |net: &&Net| net.pins.iter().any(|pin| pin.component == component.id);
                    let nets = state.netlist.nets().iter().filter(touches).map(|net| net.name.clone()).collect();
                    parts.left_out.push(LeftOut { component: component.id, reference, reason, nets });
                }
                Role::Nothing => parts.nothing_to_simulate += 1,
            }
        }
        parts
    }
}

fn role(component: &Component, symbol: Option<&Symbol>) -> Role {
    if !component.fitted {
        return Role::Nothing;
    }
    // A symbol that is missing in the project says nothing about its component.
    let Some(symbol) = symbol else { return Role::LeftOut(WhyLeftOut::NoModel) };
    // The units of a symbol can share a pin.
    let numbers: BTreeSet<&String> = symbol.pins().map(|pin| &pin.number).collect();
    if numbers.len() < 2 || NOTHING_INSIDE.contains(&&*symbol.prefix) {
        return Role::Nothing;
    }
    let numbers: Vec<&String> = numbers.into_iter().collect();
    let (Some(kind), [first, second]) = (Passive::from_prefix(&symbol.prefix), &numbers[..]) else {
        return Role::LeftOut(WhyLeftOut::NoModel);
    };
    match kind.read(&component.value) {
        Some(value) => Role::Element { kind, value: value.get(), pins: [(*first).clone(), (*second).clone()] },
        None => Role::LeftOut(WhyLeftOut::ValueUnreadable),
    }
}
