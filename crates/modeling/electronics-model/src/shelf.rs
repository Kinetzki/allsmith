use std::sync::Arc;

use crate::{Catalog, Footprint, Symbol};

/// The symbols and footprints of a project while others are copied into it (A147).
///
/// What the project has already is not copied again. Another content under the same name becomes a second copy with a
/// number, and nothing that was there changes (A174).
#[derive(Debug, Clone)]
pub struct Shelf {
    symbols: Items<Symbol>,
    footprints: Items<Footprint>,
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

    /// Somebody may have entered a height, and its 3D shapes were copied into the project as well (A137, A138).
    fn with_own_of(mut self, copy: &Self) -> Self {
        for (model, known) in self.models.iter_mut().zip(&copy.models) {
            model.copy = model.copy.take().or_else(|| known.copy.clone());
        }
        Self { id: copy.id, height: self.height.or(copy.height), ..self }
    }
}

impl Shelf {
    pub fn new(project: Catalog<'_>) -> Self {
        Self { symbols: Items::new(project.symbols), footprints: Items::new(project.footprints) }
    }

    pub fn catalog(&self) -> Catalog<'_> {
        Catalog { symbols: &self.symbols.all, footprints: &self.footprints.all }
    }

    /// The copy that the project has now. Its id is the given one only if it is new.
    pub fn take_symbol(&mut self, symbol: Symbol) -> Arc<Symbol> {
        self.symbols.take(symbol)
    }

    pub fn take_footprint(&mut self, footprint: Footprint) -> Arc<Footprint> {
        self.footprints.take(footprint)
    }

    pub fn new_symbols(&self) -> &[Arc<Symbol>] {
        &self.symbols.all[self.symbols.old..]
    }

    pub fn new_footprints(&self) -> &[Arc<Footprint>] {
        &self.footprints.all[self.footprints.old..]
    }
}

impl<T: Copied> Items<T> {
    fn new(items: &[Arc<T>]) -> Self {
        Self { all: items.to_vec(), old: items.len() }
    }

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
