use std::{collections::BTreeMap, sync::Arc};

use allsmith_electronics_model::{
    Circuit, Component, Footprint, FootprintId, SimulationModel, SimulationModelId, Symbol, SymbolId,
};

use crate::{CircuitProblem, Netlist};

#[derive(Debug, Clone)]
pub struct CircuitState {
    pub circuit: Arc<Circuit>,
    /// Those that its components and supply symbols use. One that is missing in the project is missing here (A168).
    pub symbols: BTreeMap<SymbolId, Arc<Symbol>>,
    /// Those of its components, once it has a board. Before that, they do not matter to the check (A122).
    pub footprints: Option<BTreeMap<FootprintId, Arc<Footprint>>>,
    /// Those of its components.
    pub simulation_models: BTreeMap<SimulationModelId, Arc<SimulationModel>>,
    pub netlist: Netlist,
    pub problems: Vec<CircuitProblem>,
}

impl CircuitState {
    pub fn symbol_of(&self, component: &Component) -> Option<&Arc<Symbol>> {
        self.symbols.get(&component.symbol)
    }
}
