//! What each component is to the simulation.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use allsmith_electronics_model::{
    Component, ComponentId, ComponentSimulation, ModelCopy, Passive, SimulationModel, Symbol,
};
use allsmith_electronics_state::{CircuitState, Net, NetPin};
use allsmith_simulation_state::{self as state, LeftOut, OldModel, PartInBasis, PartValue, SimulatedPart, WhyLeftOut};

use crate::{DeckError, models::Models};

/// Connectors, test points, mounting holes and marks for the assembly (A305).
const NOTHING_INSIDE: [&str; 6] = ["J", "P", "TP", "H", "MH", "FID"];
/// The field of a component that says how much its value can be off (D81).
const TOLERANCE: &str = "tolerance";

/// A component that takes part.
pub struct Simulated {
    pub component: ComponentId,
    pub reference: String,
    pub kind: Kind,
}

/// Pins are given by their numbers.
pub enum Kind {
    /// Its value says how it behaves.
    Element { kind: Passive, value: f64, pins: [String; 2] },
    /// For each copy of its model, the pins in the order of the model. None for one that stays open.
    Modelled { model: usize, copies: Vec<Vec<Option<String>>> },
}

impl Simulated {
    pub fn pin(&self, number: &str) -> NetPin {
        NetPin { component: self.component, number: number.to_owned() }
    }

    /// Those that take part, each with a name such as `R1.1`.
    pub fn pins(&self) -> Vec<(String, NetPin)> {
        let numbers: BTreeSet<&String> = match &self.kind {
            Kind::Element { pins, .. } => pins.iter().collect(),
            Kind::Modelled { copies, .. } => copies.iter().flatten().flatten().collect(),
        };
        numbers.into_iter().map(|number| (format!("{}.{number}", self.reference), self.pin(number))).collect()
    }
}

#[derive(Default)]
pub struct Parts {
    /// In the order of the circuit.
    pub simulated: Vec<Simulated>,
    pub models: Models,
    pub left_out: Vec<LeftOut>,
    pub nothing_to_simulate: usize,
    pub old_models: Vec<OldModel>,
}

enum Role<'a> {
    Element { kind: Passive, value: f64, pins: [String; 2] },
    Modelled { model: &'a Arc<SimulationModel>, copies: &'a [ModelCopy] },
    LeftOut(WhyLeftOut),
    Nothing,
}

impl Parts {
    /// `changed` has the values that are not as they are drawn.
    pub fn new(state: &CircuitState, changed: &BTreeMap<ComponentId, f64>) -> Result<Self, DeckError> {
        let mut parts = Self::default();
        for component in &state.circuit.components {
            let in_basis = || PartInBasis { component: component.id, reference: component.reference.clone() };
            let kind = match role(component, state) {
                Role::Element { kind, value, pins } => {
                    Kind::Element { kind, value: changed.get(&component.id).copied().unwrap_or(value), pins }
                }
                Role::Modelled { model, copies } => {
                    if let Some(first) = component.value_of_model() {
                        let (model, value) = (model.name.clone(), component.value.clone());
                        parts.old_models.push(OldModel { part: in_basis(), model, for_value: first.to_owned(), value });
                    }
                    let model = parts.models.place_of(model, in_basis())?;
                    let pins = parts.models.pins(model);
                    let copies = copies.iter().map(|copy| pins.iter().map(|pin| number_of(copy, pin)).collect());
                    Kind::Modelled { model, copies: copies.collect() }
                }
                Role::LeftOut(reason) => {
                    let touches = |net: &&Net| net.pins.iter().any(|pin| pin.component == component.id);
                    let nets = state.netlist.nets().iter().filter(touches).map(|net| net.name.clone()).collect();
                    parts.left_out.push(LeftOut { part: in_basis(), reason, nets });
                    continue;
                }
                Role::Nothing => {
                    parts.nothing_to_simulate += 1;
                    continue;
                }
            };
            parts.simulated.push(Simulated { component: component.id, reference: component.reference.clone(), kind });
        }
        Ok(parts)
    }

    /// The stages of each part that amplifies. A double op-amp is two of them.
    pub fn amplifying(&self) -> Vec<usize> {
        let stages = |part: &Simulated| match &part.kind {
            Kind::Element { .. } => Vec::new(),
            Kind::Modelled { model, copies } => vec![self.models.stages(*model); copies.len()],
        };
        self.simulated.iter().flat_map(stages).filter(|stages| *stages > 0).collect()
    }

    /// The gate and the source of each transistor without a capacitance, and what a real one has there at least.
    pub fn bare_gates(&self) -> Vec<([NetPin; 2], f64)> {
        let mut gates = Vec::new();
        for part in &self.simulated {
            let Kind::Modelled { model, copies } = &part.kind else { continue };
            let Some((places, least)) = self.models.bare_gate(*model) else { continue };
            for copy in copies {
                if let [Some(gate), Some(source)] = places.map(|place| copy[place].as_deref()) {
                    gates.push(([gate, source].map(|number| part.pin(number)), least));
                }
            }
        }
        gates
    }
}

/// What each component is to the simulations of the circuit, in its order.
pub fn roles(circuit: &CircuitState) -> Vec<SimulatedPart> {
    let part = |component: &Arc<Component>| SimulatedPart {
        part: PartInBasis { component: component.id, reference: component.reference.clone() },
        role: match role(component, circuit) {
            Role::Element { kind, value, .. } => state::Role::Value { value, unit: kind.into() },
            Role::Modelled { .. } => state::Role::Model,
            Role::LeftOut(reason) => state::Role::LeftOut { reason },
            Role::Nothing => state::Role::NothingToSimulate,
        },
    };
    circuit.circuit.components.iter().map(part).collect()
}

/// Those that are simulated with their value, in the order of the circuit.
pub fn part_values(circuit: &CircuitState) -> Vec<PartValue> {
    let part = |component: &Arc<Component>| {
        let Role::Element { kind, value, .. } = role(component, circuit) else { return None };
        let tolerance = component.fields.iter().find(|(name, _)| name.to_lowercase() == TOLERANCE);
        let tolerance = tolerance.map(|(_, text)| text.clone());
        Some(PartValue { component: component.id, reference: component.reference.clone(), kind, value, tolerance })
    };
    circuit.circuit.components.iter().filter_map(part).collect()
}

/// The simulator makes no difference between large and small letters.
fn number_of(copy: &ModelCopy, pin: &str) -> Option<String> {
    copy.iter().find(|(name, _)| name.to_lowercase() == pin.to_lowercase()).map(|(_, number)| number.clone())
}

fn role<'a>(component: &'a Component, state: &'a CircuitState) -> Role<'a> {
    if !component.fitted {
        return Role::Nothing;
    }
    // A symbol that is missing in the project says nothing about its component.
    let Some(symbol) = state.symbol_of(component) else { return Role::LeftOut(WhyLeftOut::NoModel) };
    match &component.simulation {
        Some(ComponentSimulation::LeftOut) => Role::Nothing,
        Some(ComponentSimulation::Model { model, copies, .. }) => match state.simulation_models.get(model) {
            Some(model) => Role::Modelled { model, copies },
            None => Role::LeftOut(WhyLeftOut::NoModel),
        },
        None => by_value(component, symbol),
    }
}

fn by_value<'a>(component: &Component, symbol: &Symbol) -> Role<'a> {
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
