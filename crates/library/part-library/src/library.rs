use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock},
    time::Instant,
};

use allsmith_electronics_model::{Footprint, FootprintId, LibraryRef, Symbol, SymbolId};
use allsmith_kicad_format::{KicadError, Source, read_footprint, read_symbol_files};

use crate::{
    Folders, KicadShapes, Library, LibraryError, OwnPart, OwnState, PartKind, PartSource, Query, SearchPage,
    ShapeError,
    own::{Contents, OwnLibrary},
    packed::{Damage, Packed},
    search::{self, Catalog},
};

/// Where the library looks.
#[derive(Debug, Clone)]
pub struct Places {
    /// The packed library that ships with allsmith.
    pub shipped: PathBuf,
    /// The user's own library. It can be missing, or come into being later.
    pub own: Option<PathBuf>,
    /// 3D shapes are too large to ship (D36).
    pub shapes: KicadShapes,
}

impl Places {
    /// The folder `library` next to the running program, and what the user has chosen.
    pub fn beside_current_exe(folders: &Folders) -> std::io::Result<Self> {
        let exe = std::env::current_exe()?;
        let shipped = exe.with_file_name("library").join("kicad.parts");
        Ok(Self { shipped, own: folders.library(), shapes: folders.shapes() })
    }
}

/// Opens its file at the first use, so a program starts without waiting for it, and without it.
pub struct PartLibrary {
    file: PathBuf,
    of_user: RwLock<Arc<OfUser>>,
    /// None until the file could be opened, and again after it turned out to be damaged.
    shipped: Mutex<Option<Arc<Shipped>>>,
}

/// What lies in folders that the user can choose.
struct OfUser {
    library: OwnLibrary,
    shapes: KicadShapes,
}

struct Shipped {
    packed: Packed,
    symbols: Catalog,
    footprints: Catalog,
}

impl PartLibrary {
    pub fn new(places: Places) -> Self {
        let Places { shipped, own, shapes } = places;
        let of_user = OfUser { library: OwnLibrary::new(own), shapes };
        Self { file: shipped, of_user: RwLock::new(Arc::new(of_user)), shipped: Mutex::new(None) }
    }

    fn of_user(&self) -> Arc<OfUser> {
        Arc::clone(&self.of_user.read().unwrap_or_else(PoisonError::into_inner))
    }

    fn contents(&self, library: &OwnLibrary) -> Arc<Contents> {
        let shipped = self.shipped().ok();
        let is_shipped = |kind: PartKind, name: &str| {
            shipped.as_ref().is_some_and(|shipped| shipped.packed.index.library(kind, name).is_some())
        };
        library.contents(&is_shipped)
    }

    fn is_shipped(&self, kind: PartKind, name: &LibraryRef) -> bool {
        let library = |shipped: Arc<Shipped>| shipped.packed.index.library(kind, &name.library).is_some();
        self.shipped().is_ok_and(library)
    }

    fn shipped(&self) -> Result<Arc<Shipped>, LibraryError> {
        let mut shipped = self.lock();
        if let Some(open) = &*shipped {
            return Ok(open.clone());
        }
        let started = Instant::now();
        let open = Arc::new(Shipped::open(&self.file).map_err(|damage| self.unavailable(damage))?);
        tracing::info!(duration_ms = started.elapsed().as_millis() as u64, "opened the library");
        *shipped = Some(open.clone());
        Ok(open)
    }

    /// KiCad's text about a part, followed by those of the parts that it is derived from.
    fn texts(&self, kind: PartKind, name: &LibraryRef) -> Result<Vec<String>, LibraryError> {
        let shipped = self.shipped()?;
        let library = shipped.packed.index.library(kind, &name.library);
        let Some((library, item)) = library.and_then(|library| Some((library, library.item(&name.name)?))) else {
            let kind = match kind {
                PartKind::Symbol => "symbol",
                PartKind::Footprint => "footprint",
            };
            return Err(LibraryError::NotFound { kind, name: name.clone() });
        };
        let items = library.ancestry(item).ok_or(Damage::Damaged);
        let texts = items.and_then(|items| items.into_iter().map(|item| shipped.packed.text(item)).collect());
        texts.map_err(|damage| {
            *self.lock() = None;
            self.unavailable(damage)
        })
    }

    fn unavailable(&self, damage: Damage) -> LibraryError {
        let file = self.file.file_name().unwrap_or_default().to_string_lossy();
        LibraryError::Unavailable { reason: format!("the file {file} with KiCad's symbols and footprints {damage}") }
    }

    fn lock(&self) -> MutexGuard<'_, Option<Arc<Shipped>>> {
        self.shipped.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Shipped {
    fn open(path: &Path) -> Result<Self, Damage> {
        let packed = Packed::open(path)?;
        let catalog = |kind| Catalog::new(packed.index.libraries(kind));
        let (symbols, footprints) = (catalog(PartKind::Symbol), catalog(PartKind::Footprint));
        Ok(Self { packed, symbols, footprints })
    }
}

impl PartSource for PartLibrary {
    fn search(&self, query: &Query) -> Result<SearchPage, LibraryError> {
        let (shipped, own) = (self.shipped()?, self.contents(&self.of_user().library));
        let started = Instant::now();
        let (of_user, of_kicad) = match query.kind {
            PartKind::Symbol => ((&own.symbols.catalog, &own.symbols.libraries[..]), &shipped.symbols),
            PartKind::Footprint => ((&own.footprints.catalog, &own.footprints.libraries[..]), &shipped.footprints),
        };
        let page = search::page(&[of_user, (of_kicad, shipped.packed.index.libraries(query.kind))], query);
        tracing::debug!(found = page.total, duration_us = started.elapsed().as_micros() as u64, "searched the library");
        Ok(page)
    }

    fn symbol(&self, name: &LibraryRef) -> Result<Symbol, LibraryError> {
        if !self.is_shipped(PartKind::Symbol, name)
            && let Some(own) = self.contents(&self.of_user().library).symbols.get(name)
        {
            return Ok(Symbol { id: SymbolId::new(), ..own.clone() });
        }
        let texts = self.texts(PartKind::Symbol, name)?;
        let file = name.to_string();
        let sources: Vec<Source<'_>> = texts.iter().map(|text| Source { file: &file, text }).collect();
        match read_symbol_files(&sources).into_iter().next() {
            Some(Ok(reading)) => Ok(Symbol { source: Some(name.clone()), ..reading.item.part }),
            Some(Err(error)) => Err(unreadable(name, error)),
            None => Err(self.unavailable(Damage::Damaged)),
        }
    }

    fn footprint(&self, name: &LibraryRef) -> Result<Footprint, LibraryError> {
        if !self.is_shipped(PartKind::Footprint, name)
            && let Some(own) = self.contents(&self.of_user().library).footprints.get(name)
        {
            return Ok(Footprint { id: FootprintId::new(), ..own.clone() });
        }
        let texts = self.texts(PartKind::Footprint, name)?;
        let source = Source { file: &name.to_string(), text: &texts.concat() };
        let part = read_footprint(source).map_err(|error| unreadable(name, error))?.item.part;
        Ok(Footprint { source: Some(name.clone()), ..part })
    }

    fn shape(&self, name: &str) -> Result<Vec<u8>, ShapeError> {
        self.of_user().shapes.step(name)
    }
}

impl Library for PartLibrary {
    fn own(&self) -> OwnState {
        let library = &self.of_user().library;
        library.state(&self.contents(library))
    }

    fn add(&self, part: OwnPart<'_>, replace: bool) -> Result<LibraryRef, LibraryError> {
        self.of_user().library.add(part, replace)
    }

    fn look_in(&self, folders: &Folders) {
        let of_user = OfUser { library: OwnLibrary::new(folders.library()), shapes: folders.shapes() };
        *self.of_user.write().unwrap_or_else(PoisonError::into_inner) = Arc::new(of_user);
    }
}

fn unreadable(name: &LibraryRef, error: KicadError) -> LibraryError {
    LibraryError::Unreadable { name: name.clone(), reason: reason(&error) }
}

/// What is wrong, without the name of the file.
pub(crate) fn reason(error: &KicadError) -> String {
    match error {
        KicadError::Unreadable { line, reason, .. } => format!("line {line}: {reason}"),
        KicadError::Version { found, .. } => format!("it was written by another version of KiCad ({found})"),
    }
}
