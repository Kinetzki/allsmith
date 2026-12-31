use std::{
    collections::BTreeMap,
    sync::{Mutex, MutexGuard, PoisonError},
};

use allsmith_electronics_model::{ComponentModel, Footprint, LibraryRef, Symbol};

use crate::{
    Entry, Folders, Library, LibraryError, OwnPart, OwnState, PartKind, PartSimulation, PartSource, Query, SearchPage,
    ShapeError, SimilarPart,
};

/// Holds what a test puts into it. Its search finds names that contain the text.
#[derive(Default)]
pub struct MemoryLibrary {
    parts: Mutex<Parts>,
}

#[derive(Default)]
struct Parts {
    symbols: Vec<Symbol>,
    footprints: Vec<Footprint>,
    shapes: BTreeMap<String, Vec<u8>>,
    /// By the footprint and by what its shape calls them.
    shapes_from_files: BTreeMap<(LibraryRef, String), Vec<u8>>,
    /// By what the footprint is called that they are similar to.
    similar: BTreeMap<String, Vec<SimilarPart>>,
    simulations: BTreeMap<LibraryRef, PartSimulation>,
    model_files: BTreeMap<String, Vec<u8>>,
    folders: Folders,
}

impl MemoryLibrary {
    /// Parts are found by their `source`, which all of them need.
    pub fn new(symbols: impl IntoIterator<Item = Symbol>, footprints: impl IntoIterator<Item = Footprint>) -> Self {
        let (symbols, footprints) = (symbols.into_iter().collect(), footprints.into_iter().collect());
        Self { parts: Mutex::new(Parts { symbols, footprints, ..Parts::default() }) }
    }

    /// Puts a STEP file where footprints find it by this name. Before the first one, no KiCad is installed.
    pub fn add_shape(&self, name: &str, file: &[u8]) {
        self.parts().shapes.insert(name.to_owned(), file.to_vec());
    }

    /// Says which footprints are similar to those with this name, the best first.
    pub fn add_similar(&self, name: &str, similar: Vec<SimilarPart>) {
        self.parts().similar.insert(name.to_owned(), similar);
    }

    /// Says how the symbol with this source behaves. All others have no model.
    pub fn add_simulation(&self, symbol: LibraryRef, simulation: PartSimulation) {
        self.parts().simulations.insert(symbol, simulation);
    }

    /// Puts it among KiCad's symbols.
    pub fn add_model_file(&self, name: &str, file: &[u8]) {
        self.parts().model_files.insert(name.to_owned(), file.to_vec());
    }

    /// Puts the part in the place of the one with the same source.
    pub fn replace_symbol(&self, symbol: Symbol) {
        let mut parts = self.parts();
        parts.symbols.retain(|known| known.source != symbol.source);
        parts.symbols.push(symbol);
    }

    pub fn replace_footprint(&self, footprint: Footprint) {
        let mut parts = self.parts();
        parts.footprints.retain(|known| known.source != footprint.source);
        parts.footprints.push(footprint);
    }

    fn parts(&self) -> MutexGuard<'_, Parts> {
        self.parts.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl PartSource for MemoryLibrary {
    fn search(&self, query: &Query) -> Result<SearchPage, LibraryError> {
        let parts = self.parts();
        let entry = |source: &Option<LibraryRef>, description: &String, pins: usize| {
            let name = source.clone()?;
            query.fits(&name.to_string()).then(|| Entry { name, description: description.clone(), pins: pins as u32 })
        };
        let entries: Vec<Entry> = match query.kind {
            PartKind::Symbol => {
                let symbols = parts.symbols.iter();
                symbols.filter_map(|part| entry(&part.source, &part.description, part.pins().count())).collect()
            }
            PartKind::Footprint => {
                let footprints = parts.footprints.iter();
                footprints.filter_map(|part| entry(&part.source, &part.description, part.pads.len())).collect()
            }
        };
        Ok(SearchPage { total: entries.len() as u32, entries })
    }

    fn symbol(&self, name: &LibraryRef) -> Result<Symbol, LibraryError> {
        let parts = self.parts();
        let found = parts.symbols.iter().find(|symbol| symbol.source.as_ref() == Some(name)).cloned();
        found.ok_or_else(|| LibraryError::NotFound { kind: "symbol", name: name.clone() })
    }

    fn footprint(&self, name: &LibraryRef) -> Result<Footprint, LibraryError> {
        let parts = self.parts();
        let found = parts.footprints.iter().find(|footprint| footprint.source.as_ref() == Some(name)).cloned();
        found.ok_or_else(|| LibraryError::NotFound { kind: "footprint", name: name.clone() })
    }

    fn shape(&self, name: &str) -> Result<Vec<u8>, ShapeError> {
        let parts = self.parts();
        if parts.shapes.is_empty() {
            return Err(ShapeError::NoFolder);
        }
        parts.shapes.get(name).cloned().ok_or_else(|| ShapeError::NotFound { name: name.to_owned() })
    }

    fn shape_from_file(&self, footprint: &LibraryRef, shape: &ComponentModel) -> Result<Vec<u8>, LibraryError> {
        let file = self.parts().shapes_from_files.get(&(footprint.clone(), shape.file.clone())).cloned();
        file.ok_or_else(|| LibraryError::NotFound { kind: "3D shape for", name: footprint.clone() })
    }

    fn similar(&self, footprint: &Footprint) -> Result<Vec<SimilarPart>, LibraryError> {
        Ok(self.parts().similar.get(&footprint.name).cloned().unwrap_or_default())
    }

    fn simulation(&self, symbol: &LibraryRef) -> Result<PartSimulation, LibraryError> {
        self.symbol(symbol)?;
        Ok(self.parts().simulations.get(symbol).cloned().unwrap_or_default())
    }

    fn kicad_model_file(&self, name: &str) -> Result<Vec<u8>, LibraryError> {
        let file = self.parts().model_files.get(name).cloned();
        file.ok_or_else(|| LibraryError::NoModelFile { name: name.to_owned() })
    }
}

/// Parts that are added keep their contents. Folders are remembered, but nothing is read from them.
impl Library for MemoryLibrary {
    fn own(&self) -> OwnState {
        let folder = self.parts().folders.library.as_ref().map(|folder| folder.display().to_string());
        OwnState { folder, ..OwnState::default() }
    }

    fn add(&self, part: OwnPart<'_>, replace: bool) -> Result<LibraryRef, LibraryError> {
        let name = LibraryRef::own(match part {
            OwnPart::Symbol { symbol, .. } => &symbol.name,
            OwnPart::Footprint { footprint, .. } => &footprint.name,
        });
        let is_there = match part {
            OwnPart::Symbol { .. } => self.symbol(&name).is_ok(),
            OwnPart::Footprint { .. } => self.footprint(&name).is_ok(),
        };
        if is_there && !replace {
            return Err(LibraryError::Exists { name });
        }
        let source = Some(name.clone());
        match part {
            OwnPart::Symbol { symbol, model } => {
                self.replace_symbol(Symbol { source, ..symbol.clone() });
                self.add_simulation(name.clone(), PartSimulation { model: model.cloned(), left_out: Vec::new() });
            }
            OwnPart::Footprint { footprint, shapes } => {
                let mut footprint = Footprint { source, ..footprint.clone() };
                footprint.models.retain_mut(|shape| {
                    if !shape.is_from_file() {
                        return true;
                    }
                    let Some(file) = shape.copy.take().and_then(|copy| shapes.get(&copy)) else { return false };
                    self.parts().shapes_from_files.insert((name.clone(), shape.file.clone()), file.clone());
                    true
                });
                self.replace_footprint(footprint);
            }
        }
        Ok(name)
    }

    fn look_in(&self, folders: &Folders) {
        self.parts().folders = folders.clone();
    }
}
