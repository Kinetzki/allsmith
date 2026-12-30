use std::sync::Arc;

use crate::{Catalog, ComponentModel, Footprint, SimulationModel, Symbol};

/// The symbols, footprints and simulation models of a project while others are copied into it (A147).
///
/// What the project has already is not copied again. Another content under the same name becomes a second copy with a
/// number, and nothing that was there changes (A174).
#[derive(Debug, Clone)]
pub struct Shelf {
    symbols: Items<Symbol>,
    footprints: Items<Footprint>,
    simulation_models: Items<SimulationModel>,
}

#[derive(Debug, Clone)]
struct Items<T> {
    all: Vec<Arc<T>>,
    /// How many of them the project had before.
    old: usize,
}

trait Copied: Clone + PartialEq {
    fn name(&self) -> &str;
    fn called(self, name: String) -> Self;
    /// With whatever only the project's copy can know.
    fn with_own_of(self, copy: &Self) -> Self;
}

impl Copied for Symbol {
    fn name(&self) -> &str {
        &self.name
    }

    fn called(self, name: String) -> Self {
        Self { name, ..self }
    }

    fn with_own_of(self, copy: &Self) -> Self {
        Self { id: copy.id, ..self }
    }
}

impl Copied for Footprint {
    fn name(&self) -> &str {
        &self.name
    }

    fn called(self, name: String) -> Self {
        Self { name, ..self }
    }

    /// Somebody may have entered a height or chosen 3D shapes for it, and those of KiCad were copied into the project as
    /// well (A137, A138, A563).
    fn with_own_of(mut self, copy: &Self) -> Self {
        let is_chosen = |model: &ComponentModel| model.origin.is_some();
        if copy.models.iter().any(is_chosen) && !self.models.iter().any(is_chosen) {
            self.models.clone_from(&copy.models);
        }
        for (model, known) in self.models.iter_mut().zip(&copy.models) {
            model.copy = model.copy.take().or_else(|| known.copy.clone());
        }
        Self { id: copy.id, height: self.height.or(copy.height), ..self }
    }
}

impl Shelf {
    pub fn new(project: Catalog<'_>) -> Self {
        Self {
            symbols: Items::new(project.symbols),
            footprints: Items::new(project.footprints),
            simulation_models: Items::new(project.simulation_models),
        }
    }

    pub fn catalog(&self) -> Catalog<'_> {
        Catalog {
            symbols: &self.symbols.all,
            footprints: &self.footprints.all,
            simulation_models: &self.simulation_models.all,
        }
    }

    /// The copy that the project has now. Its id is the given one only if it is new.
    pub fn take_symbol(&mut self, symbol: Symbol) -> Arc<Symbol> {
        self.symbols.take(symbol)
    }

    pub fn take_footprint(&mut self, footprint: Footprint) -> Arc<Footprint> {
        self.footprints.take(footprint)
    }

    /// The project's own when it has one that behaves the same, whatever that is called (A362).
    pub fn take_simulation_model(&mut self, model: SimulationModel) -> Arc<SimulationModel> {
        let known = self.simulation_models.all.iter().find(|known| known.behavior == model.behavior);
        if let Some(known) = known {
            return Arc::clone(known);
        }
        let model = Arc::new(model);
        self.simulation_models.all.push(Arc::clone(&model));
        model
    }

    pub fn new_symbols(&self) -> &[Arc<Symbol>] {
        self.symbols.new_ones()
    }

    pub fn new_footprints(&self) -> &[Arc<Footprint>] {
        self.footprints.new_ones()
    }

    pub fn new_simulation_models(&self) -> &[Arc<SimulationModel>] {
        self.simulation_models.new_ones()
    }
}

impl<T> Items<T> {
    fn new(items: &[Arc<T>]) -> Self {
        Self { all: items.to_vec(), old: items.len() }
    }

    fn new_ones(&self) -> &[Arc<T>] {
        &self.all[self.old..]
    }
}

impl<T: Copied> Items<T> {
    fn take(&mut self, item: T) -> Arc<T> {
        let is_same = |known: &&Arc<T>| {
            is_copy_name(known.name(), item.name())
                && ***known == item.clone().with_own_of(known).called(known.name().to_owned())
        };
        if let Some(known) = self.all.iter().find(is_same) {
            return Arc::clone(known);
        }
        let name = self.free_name(item.name());
        let copy = Arc::new(item.called(name));
        self.all.push(Arc::clone(&copy));
        copy
    }

    /// `R`, then `R_2`, `R_3` and so on.
    fn free_name(&self, name: &str) -> String {
        let is_free = |name: &str| self.all.iter().all(|item| item.name() != name);
        if is_free(name) {
            return name.to_owned();
        }
        let mut numbered = (2_u32..).map(|number| format!("{name}_{number}"));
        numbered.find(|name| is_free(name)).unwrap_or_else(|| name.to_owned())
    }
}

fn is_copy_name(name: &str, original: &str) -> bool {
    match name.strip_prefix(original) {
        Some("") => true,
        Some(rest) => rest.strip_prefix('_').is_some_and(|number| number.parse::<u32>().is_ok()),
        None => false,
    }
}
