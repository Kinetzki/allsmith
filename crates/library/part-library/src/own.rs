//! The user's own library: a folder with files of KiCad, outside every project (D51, A148, A244).

mod files;
mod models;
mod reading;
mod shapes;
mod writing;

use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError},
    time::Instant,
};

use allsmith_electronics_model::{ComponentModel, Footprint, FootprintId, LibraryRef, Symbol};
use allsmith_kicad_format::SymbolSimulation;
use serde::Serialize;
use ts_rs::TS;

use crate::{LibraryError, OwnPart, PartKind, packed::Library, search::Catalog};
use files::Found;
use shapes::OwnFootprint;

/// A file of the own library whose parts nobody can use.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct SkippedFile {
    /// Within the folder of the library.
    pub file: String,
    pub reason: String,
}

/// The own library as the settings show it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export, rename = "OwnLibrary")]
pub struct OwnState {
    /// None only when nothing is chosen and the user has no folder for documents.
    pub folder: Option<String>,
    /// It comes into being with the first part.
    pub exists: bool,
    pub skipped: Vec<SkippedFile>,
}

/// Reads its folder again whenever something in it has changed.
pub struct OwnLibrary {
    folder: Option<PathBuf>,
    read: Mutex<(Found, Arc<Contents>)>,
}

#[derive(Default)]
pub struct Contents {
    pub symbols: Parts<(Symbol, SymbolSimulation)>,
    pub footprints: Parts<OwnFootprint>,
    pub skipped: Vec<SkippedFile>,
}

/// All parts of one kind, ready for use.
pub struct Parts<T> {
    pub libraries: Vec<Library>,
    pub catalog: Catalog,
    parts: BTreeMap<LibraryRef, T>,
}

impl<T> Default for Parts<T> {
    fn default() -> Self {
        Self { libraries: Vec::new(), catalog: Catalog::new(&[]), parts: BTreeMap::new() }
    }
}

impl<T> Parts<T> {
    pub fn get(&self, name: &LibraryRef) -> Option<&T> {
        self.parts.get(name)
    }
}

impl OwnLibrary {
    /// Without a folder, or as long as it does not exist, the library is empty.
    pub fn new(folder: Option<PathBuf>) -> Self {
        Self { folder, read: Mutex::default() }
    }

    /// `is_shipped` knows the libraries that come with allsmith, because a name must never mean two parts.
    pub fn contents(&self, is_shipped: &dyn Fn(PartKind, &str) -> bool) -> Arc<Contents> {
        let Some(folder) = &self.folder else { return Arc::default() };
        let mut read = self.read.lock().unwrap_or_else(PoisonError::into_inner);
        let found = files::walk(folder, is_shipped);
        if found != read.0 {
            let started = Instant::now();
            let contents = Arc::new(Contents::read(folder, &found));
            let duration_ms = started.elapsed().as_millis() as u64;
            tracing::info!(duration_ms, skipped = contents.skipped.len(), "read the own library");
            *read = (found, contents);
        }
        Arc::clone(&read.1)
    }

    /// With an id of its own.
    pub fn footprint(&self, contents: &Contents, name: &LibraryRef) -> Option<Footprint> {
        let known = contents.footprints.get(name)?;
        Some(Footprint { id: FootprintId::new(), ..known.with_shapes(self.folder.as_deref()?) })
    }

    /// The file of one of the shapes that a footprint has here.
    pub fn shape_file(
        &self,
        contents: &Contents,
        name: &LibraryRef,
        shape: &ComponentModel,
    ) -> Result<Vec<u8>, LibraryError> {
        let missing = || LibraryError::NotFound { kind: "footprint", name: name.clone() };
        let known = contents.footprints.get(name).ok_or_else(missing)?;
        let folder = self.folder.as_deref().ok_or(LibraryError::NoFolder)?;
        known.file(folder, shape).map_err(|reason| LibraryError::Unreadable { name: name.clone(), reason })
    }

    /// A file with models, by the path that one of the symbols gives it.
    pub fn model_file(&self, path: &str) -> Result<Vec<u8>, String> {
        let folder = self.folder.as_deref().ok_or_else(|| LibraryError::NoFolder.to_string())?;
        models::read(folder, path)
    }

    /// Returns what the part is called there.
    pub fn add(&self, part: OwnPart<'_>, replace: bool) -> Result<LibraryRef, LibraryError> {
        writing::write(self.folder.as_deref().ok_or(LibraryError::NoFolder)?, part, replace)
    }

    pub fn state(&self, contents: &Contents) -> OwnState {
        OwnState {
            folder: self.folder.as_ref().map(|folder| folder.display().to_string()),
            exists: self.folder.as_ref().is_some_and(|folder| folder.is_dir()),
            skipped: contents.skipped.clone(),
        }
    }
}
