use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use allsmith_doc_model::{Command, Project};
use allsmith_electronics_model::{
    Catalog, CircuitEdit, ComponentSimulation, Footprint, FootprintId, LibraryRef, Shelf, SimulationModel,
    SimulationModelId, Symbol, SymbolId,
};

use crate::Parts;

/// Copies parts from the library into the project (A147).
pub struct Copies<'a, P: Parts> {
    library: &'a P,
    shelf: Shelf,
    /// What was asked for, so that the library has to answer only once.
    known_symbols: BTreeMap<LibraryRef, Arc<Symbol>>,
    known_footprints: BTreeMap<LibraryRef, Result<Arc<Footprint>, P::Error>>,
    known_simulations: BTreeMap<LibraryRef, Option<ComponentSimulation>>,
}

impl<'a, P: Parts> Copies<'a, P> {
    pub fn new(project: &Project, library: &'a P) -> Self {
        let shelf = Shelf::new(project.catalog());
        Self {
            library,
            shelf,
            known_symbols: BTreeMap::new(),
            known_footprints: BTreeMap::new(),
            known_simulations: BTreeMap::new(),
        }
    }

    pub fn catalog(&self) -> Catalog<'_> {
        self.shelf.catalog()
    }

    pub fn symbol(&mut self, name: &LibraryRef) -> Result<Arc<Symbol>, P::Error> {
        if let Some(known) = self.known_symbols.get(name) {
            return Ok(Arc::clone(known));
        }
        let symbol = self.library.symbol(name)?;
        let copy = self.shelf.take_symbol(Symbol { id: SymbolId::new(), source: Some(name.clone()), ..symbol });
        self.known_symbols.insert(name.clone(), Arc::clone(&copy));
        Ok(copy)
    }

    pub fn footprint(&mut self, name: &LibraryRef) -> Result<Arc<Footprint>, P::Error> {
        if let Some(Ok(known)) = self.known_footprints.get(name) {
            return Ok(Arc::clone(known));
        }
        if let Some(Err(error)) = self.known_footprints.remove(name) {
            return Err(error);
        }
        let footprint = self.library.footprint(name)?;
        let footprint = Footprint { id: FootprintId::new(), source: Some(name.clone()), ..footprint };
        let copy = self.shelf.take_footprint(footprint);
        self.known_footprints.insert(name.clone(), Ok(Arc::clone(&copy)));
        Ok(copy)
    }

    /// None if the library does not have what one of its symbols proposes.
    pub fn proposed_footprint(&mut self, name: &LibraryRef) -> Option<Arc<Footprint>> {
        match self.footprint(name) {
            Ok(footprint) => Some(footprint),
            Err(error) => {
                self.known_footprints.insert(name.clone(), Err(error));
                None
            }
        }
    }

    /// How a new component with this symbol is simulated (A322).
    pub fn simulation(&mut self, symbol: &LibraryRef) -> Option<ComponentSimulation> {
        if let Some(known) = self.known_simulations.get(symbol) {
            return known.clone();
        }
        let simulation = self.library.simulation(symbol).map(|(model, copies)| {
            let model = SimulationModel { id: SimulationModelId::new(), ..model };
            ComponentSimulation::Model { model: self.shelf.take_simulation_model(model).id, copies }
        });
        self.known_simulations.insert(symbol.clone(), simulation.clone());
        simulation
    }

    /// What adds those of the new copies to the project that the edits use.
    pub fn commands(&self, edits: &[CircuitEdit]) -> Vec<Command> {
        let (mut symbols, mut footprints, mut models) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
        for edit in edits {
            match edit {
                CircuitEdit::AddComponent { component } => {
                    symbols.insert(component.symbol);
                    footprints.extend(component.footprint);
                    if let Some(ComponentSimulation::Model { model, .. }) = &component.simulation {
                        models.insert(*model);
                    }
                }
                CircuitEdit::SetDetails { details, .. } => footprints.extend(details.footprint),
                CircuitEdit::Draw { supplies, .. } => symbols.extend(supplies.iter().map(|supply| supply.symbol)),
                _ => {}
            }
        }
        let symbols = self.shelf.new_symbols().iter().filter(|symbol| symbols.contains(&symbol.id)).cloned();
        let footprints = self.shelf.new_footprints().iter().filter(|part| footprints.contains(&part.id)).cloned();
        let models = self.shelf.new_simulation_models().iter().filter(|model| models.contains(&model.id)).cloned();
        let symbols = symbols.map(|symbol| Command::AddSymbol { symbol });
        let footprints = footprints.map(|footprint| Command::AddFootprint { footprint });
        let models = models.map(|simulation_model| Command::AddSimulationModel { simulation_model });
        symbols.chain(footprints).chain(models).collect()
    }
}
