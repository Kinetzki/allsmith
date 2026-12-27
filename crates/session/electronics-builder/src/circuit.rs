use std::{collections::BTreeMap, sync::Arc};

use allsmith_doc_model::Project;
use allsmith_electronics_model::{
    Circuit, Footprint, FootprintId, SimulationModel, SimulationModelId, Symbol, SymbolId,
};
use allsmith_electronics_state::CircuitState;

use crate::{accepted::annotate_circuit, links::broken_in_circuit};

pub fn state(project: &Project, circuit: &Arc<Circuit>, before: Option<&Arc<CircuitState>>) -> Arc<CircuitState> {
    let symbols = used_symbols(project, circuit);
    let has_board = project.boards.iter().any(|board| board.circuit == Some(circuit.id));
    let footprints = has_board.then(|| used_footprints(project, circuit));
    let simulation_models = used_simulation_models(project, circuit);
    let is_current = |before: &&Arc<CircuitState>| {
        Arc::ptr_eq(&before.circuit, circuit)
            && is_same(&before.symbols, &symbols)
            && is_same(&before.simulation_models, &simulation_models)
            && match (&before.footprints, &footprints) {
                (Some(old), Some(new)) => is_same(old, new),
                (old, new) => old.is_none() && new.is_none(),
            }
    };
    if let Some(before) = before.filter(is_current) {
        return Arc::clone(before);
    }
    let netlist = allsmith_netlister::nets(circuit, &symbols);
    let problems = broken_in_circuit(project, circuit);
    let circuit = Arc::clone(circuit);
    let mut state = CircuitState { circuit, symbols, footprints, simulation_models, netlist, problems };
    let found = allsmith_circuit_checker::check(&state);
    state.problems.extend(found);
    annotate_circuit(&mut state);
    Arc::new(state)
}

fn is_same<K, T>(old: &BTreeMap<K, Arc<T>>, new: &BTreeMap<K, Arc<T>>) -> bool {
    old.len() == new.len() && old.values().zip(new.values()).all(|(old, new)| Arc::ptr_eq(old, new))
}

fn used_footprints(project: &Project, circuit: &Circuit) -> BTreeMap<FootprintId, Arc<Footprint>> {
    let used = circuit.components.iter().filter_map(|component| component.footprint);
    used.filter_map(|id| Some((id, Arc::clone(project.catalog().footprint(id).ok()?)))).collect()
}

fn used_simulation_models(project: &Project, circuit: &Circuit) -> BTreeMap<SimulationModelId, Arc<SimulationModel>> {
    let used = circuit.components.iter().filter_map(|component| component.simulation_model());
    used.filter_map(|id| Some((id, Arc::clone(project.catalog().simulation_model(id).ok()?)))).collect()
}

fn used_symbols(project: &Project, circuit: &Circuit) -> BTreeMap<SymbolId, Arc<Symbol>> {
    let supplies = circuit.pages.iter().flat_map(|page| &page.supplies).map(|supply| supply.symbol);
    let used = circuit.components.iter().map(|component| component.symbol).chain(supplies);
    let mut symbols = BTreeMap::new();
    for id in used {
        if !symbols.contains_key(&id)
            && let Ok(symbol) = project.catalog().symbol(id)
        {
            symbols.insert(id, Arc::clone(symbol));
        }
    }
    symbols
}
