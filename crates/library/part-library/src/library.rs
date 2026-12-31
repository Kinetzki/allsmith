use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock},
    time::Instant,
};

use allsmith_electronics_model::{ComponentModel, Footprint, LibraryRef, Symbol, SymbolId};
use allsmith_kicad_format::{
    KicadError, LeftOut, LibraryPart, ModelPlace, Source, SymbolSimulation, read_footprint, read_symbol_files,
};

use crate::{
    Folders, KicadShapes, Library, LibraryError, OwnPart, OwnState, PartKind, PartSimulation, PartSource, Query,
    SearchPage, ShapeError, SimilarPart,
    own::{Contents, OwnLibrary},
    packed::{Damage, Packed},
    search::{self, Catalog},
    similar,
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
        let texts = items.and_then(|items| items.into_iter().map(|item| shipped.packed.text(item.place)).collect());
        texts.map_err(|damage| self.closed(damage))
    }

    fn find_symbol(&self, name: &LibraryRef) -> Result<(Symbol, SymbolSimulation), LibraryError> {
        if !self.is_shipped(PartKind::Symbol, name)
            && let Some((own, simulation)) = self.contents(&self.of_user().library).symbols.get(name)
        {
            return Ok((Symbol { id: SymbolId::new(), ..own.clone() }, simulation.clone()));
        }
        let texts = self.texts(PartKind::Symbol, name)?;
        let found = read_symbol_files(&sources(&name.to_string(), &texts)).into_iter().next();
        let read = found.ok_or_else(|| self.unavailable(Damage::Damaged))?;
        let LibraryPart { part, simulation, .. } = read.map_err(|error| unreadable(name, error))?.item;
        Ok((Symbol { source: Some(name.clone()), ..part }, simulation))
    }

    /// The next one who asks for something opens the file again.
    fn closed(&self, damage: Damage) -> LibraryError {
        *self.lock() = None;
        self.unavailable(damage)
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
        self.find_symbol(name).map(|(symbol, _)| symbol)
    }

    fn footprint(&self, name: &LibraryRef) -> Result<Footprint, LibraryError> {
        let own = &self.of_user().library;
        if !self.is_shipped(PartKind::Footprint, name)
            && let Some(footprint) = own.footprint(&self.contents(own), name)
        {
            return Ok(footprint);
        }
        let texts = self.texts(PartKind::Footprint, name)?;
        let source = Source { file: &name.to_string(), text: &texts.concat() };
        let part = read_footprint(source).map_err(|error| unreadable(name, error))?.item.part;
        Ok(Footprint { source: Some(name.clone()), ..part })
    }

    fn shape(&self, name: &str) -> Result<Vec<u8>, ShapeError> {
        self.of_user().shapes.step(name)
    }

    fn shape_from_file(&self, footprint: &LibraryRef, shape: &ComponentModel) -> Result<Vec<u8>, LibraryError> {
        let own = &self.of_user().library;
        own.shape_file(&self.contents(own), footprint, shape)
    }

    fn similar(&self, footprint: &Footprint) -> Result<Vec<SimilarPart>, LibraryError> {
        let (shipped, of_user) = (self.shipped()?, self.of_user());
        let started = Instant::now();
        let found = similar::find(footprint, &shipped.packed, &of_user.shapes);
        let found = found.map_err(|damage| self.closed(damage))?;
        tracing::debug!(
            found = found.len(),
            duration_us = started.elapsed().as_micros() as u64,
            "looked for similar footprints"
        );
        Ok(found)
    }

    fn simulation(&self, symbol: &LibraryRef) -> Result<PartSimulation, LibraryError> {
        let (part, simulation) = self.find_symbol(symbol)?;
        let files = |place: ModelPlace<'_>| match place {
            ModelPlace::KicadSymbols(file) => self.kicad_model_file(file).map_err(|error| error.to_string()),
            ModelPlace::Project(_) if self.is_shipped(PartKind::Symbol, symbol) => {
                Err("it does not come with KiCad's symbols".to_owned())
            }
            ModelPlace::Project(path) => self.of_user().library.model_file(path),
        };
        Ok(match simulation.model(&part, &files) {
            Ok(model) => PartSimulation { model, left_out: Vec::new() },
            Err(what) => {
                let lost = LeftOut { file: symbol.to_string(), what, count: 1, line: 0 };
                PartSimulation { model: None, left_out: vec![lost] }
            }
        })
    }

    fn kicad_model_file(&self, name: &str) -> Result<Vec<u8>, LibraryError> {
        let shipped = self.shipped()?;
        let Some(file) = shipped.packed.index.model_file(name) else {
            return Err(LibraryError::NoModelFile { name: name.to_owned() });
        };
        shipped.packed.text(file.place).map(String::into_bytes).map_err(|damage| self.closed(damage))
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

fn sources<'t>(file: &'t str, texts: &'t [String]) -> Vec<Source<'t>> {
    texts.iter().map(|text| Source { file, text }).collect()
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
