//! Cables between plugs, also of different circuits.

use std::sync::Arc;

use allsmith_circuit_checker::{CableWire, Plug, compare_plugs, is_plug};
use allsmith_doc_model::{CircuitId, ComponentId};
use allsmith_electronics_model::{Component, reading_order};
use allsmith_electronics_state::CircuitState;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::ProjectView;
use crate::{SessionError, model::not_found};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct PlugName {
    pub circuit: CircuitId,
    /// Its reference, such as `J1`, or its id.
    pub component: String,
}

/// What a cable between two plugs would connect.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Cable {
    /// Those first that do not go together.
    pub wires: Vec<CableWire>,
    /// The references of those that do not look like plugs.
    pub no_plugs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct KnownPlug {
    pub circuit: CircuitId,
    pub component: ComponentId,
    pub reference: String,
    pub value: String,
}

impl ProjectView<'_> {
    /// A plug can also be compared with itself. In reverse, this tells what happens when it is put in the wrong way
    /// around.
    pub fn cable(&self, one: &PlugName, other: &PlugName, is_reversed: bool) -> Result<Cable, SessionError> {
        let (one_state, other_state) = (self.circuit(one.circuit)?, self.circuit(other.circuit)?);
        let plugs = [plug(&one_state, &one.component)?, plug(&other_state, &other.component)?];
        let looks_like_one = |plug: &&Plug| {
            let symbol = plug.state.symbol_of(plug.component);
            symbol.is_some_and(|symbol| is_plug(plug.component, symbol))
        };
        let others = plugs.iter().filter(|plug| !looks_like_one(plug));
        let no_plugs = others.map(|plug| plug.component.reference.clone()).collect();
        Ok(Cable { wires: compare_plugs(plugs[0], plugs[1], is_reversed), no_plugs })
    }

    /// Whatever looks like a plug, circuit by circuit.
    pub fn plugs(&self) -> Vec<KnownPlug> {
        let project = &self.model().project;
        let looks_like_one = |component: &&Arc<Component>| {
            let symbol = project.catalog().symbol(component.symbol);
            symbol.is_ok_and(|symbol| is_plug(component, symbol))
        };
        let plugs = project.circuits.iter().flat_map(|circuit| {
            let mut plugs: Vec<_> = circuit.components.iter().filter(looks_like_one).collect();
            plugs.sort_by_cached_key(|component| reading_order(&component.reference));
            plugs.into_iter().map(|component| KnownPlug {
                circuit: circuit.id,
                component: component.id,
                reference: component.reference.clone(),
                value: component.value.clone(),
            })
        });
        plugs.collect()
    }
}

fn plug<'a>(state: &'a CircuitState, name: &str) -> Result<Plug<'a>, SessionError> {
    let by_id = name.parse().ok().and_then(|id| state.circuit.component(id));
    let component = by_id.or_else(|| state.circuit.by_reference(name)).ok_or_else(|| not_found("component", name))?;
    Ok(Plug { state, component })
}
