//! Symbols and footprints for a project: the library, and parts that only the project has.

use std::{collections::BTreeSet, sync::Arc};

use allsmith_doc_model::{Command, Project};
use allsmith_electronics_model::{ComponentModel, Footprint, LibraryRef, Shelf, Symbol};
use allsmith_kicad_format::{LeftOut, PartModel};
use allsmith_part_library::{
    Entry, LibraryError, PartKind, PartSimulation, PartSource, Query, SearchPage, ShapeError, SimilarPart,
};

use crate::{ErrorCode, SessionError};

/// The library as one project sees it. A part that was described or taken from a file may be nowhere but in the
/// project, and there it can have been corrected, so the project's copy of it counts (A245).
pub struct ElectronicParts<'a> {
    project: Arc<Project>,
    library: &'a dyn PartSource,
}

impl<'a> ElectronicParts<'a> {
    pub(crate) fn new(project: &Arc<Project>, library: &'a dyn PartSource) -> Self {
        Self { project: Arc::clone(project), library }
    }

    /// Those that a search in the library does not find.
    fn only_here(&self, query: &Query) -> Vec<Entry> {
        let is_missing = |source: &&LibraryRef| match query.kind {
            PartKind::Symbol => self.library.symbol(source).is_err(),
            PartKind::Footprint => self.library.footprint(source).is_err(),
        };
        let entry = |source: &Option<LibraryRef>, description: &str, pins: BTreeSet<&str>| {
            let name = source.as_ref().filter(|source| source.library == LibraryRef::OWN)?;
            let fits = query.fits(&format!("{name}\n{description}"));
            let name = fits.then_some(name).filter(is_missing)?.clone();
            let pins = pins.iter().filter(|number| !number.is_empty()).count();
            Some(Entry { name, description: description.to_owned(), pins: u32::try_from(pins).unwrap_or(u32::MAX) })
        };
        match query.kind {
            PartKind::Symbol => {
                let symbols = self.project.symbols.iter().map(|part| {
                    let numbers = part.pins().map(|pin| pin.number.as_str());
                    entry(&part.source, &part.description, numbers.collect())
                });
                symbols.flatten().collect()
            }
            PartKind::Footprint => {
                let footprints = self.project.footprints.iter().map(|part| {
                    let numbers = part.pads.iter().map(|pad| pad.number.as_str());
                    entry(&part.source, &part.description, numbers.collect())
                });
                footprints.flatten().collect()
            }
        }
    }
}

impl PartSource for ElectronicParts<'_> {
    /// The project's own parts come first.
    fn search(&self, query: &Query) -> Result<SearchPage, LibraryError> {
        let mut own = self.only_here(query);
        let mut page = self.library.search(query)?;
        page.total = page.total.saturating_add(u32::try_from(own.len()).unwrap_or(u32::MAX));
        if query.page == 0 {
            own.append(&mut page.entries);
            page.entries = own;
        }
        Ok(page)
    }

    fn symbol(&self, name: &LibraryRef) -> Result<Symbol, LibraryError> {
        match self.project.symbols.iter().find(|symbol| is_own(&symbol.source, name)) {
            Some(symbol) => Ok(Symbol::clone(symbol)),
            None => self.library.symbol(name),
        }
    }

    fn footprint(&self, name: &LibraryRef) -> Result<Footprint, LibraryError> {
        match self.project.footprints.iter().find(|footprint| is_own(&footprint.source, name)) {
            Some(footprint) => Ok(Footprint::clone(footprint)),
            None => self.library.footprint(name),
        }
    }

    fn shape(&self, name: &str) -> Result<Vec<u8>, ShapeError> {
        self.library.shape(name)
    }

    fn shape_from_file(&self, footprint: &LibraryRef, shape: &ComponentModel) -> Result<Vec<u8>, LibraryError> {
        self.library.shape_from_file(footprint, shape)
    }

    fn similar(&self, footprint: &Footprint) -> Result<Vec<SimilarPart>, LibraryError> {
        self.library.similar(footprint)
    }

    /// What the library knows counts for the project's copy as well, as long as that still has the pins for it.
    fn simulation(&self, symbol: &LibraryRef) -> Result<PartSimulation, LibraryError> {
        let found = self.library.simulation(symbol);
        let Some(copy) = self.project.symbols.iter().find(|known| is_own(&known.source, symbol)) else { return found };
        let mut found = match found {
            Err(LibraryError::NotFound { .. }) => PartSimulation::default(),
            found => found?,
        };
        if let Some((model, pin)) = found.model.as_ref().and_then(|model| Some((model, missing_pin(copy, model)?))) {
            let what = format!("pin {pin} for the simulation model {}", model.model.name);
            found.left_out.push(LeftOut { file: symbol.to_string(), what, count: 1, line: 0 });
            found.model = None;
        }
        Ok(found)
    }

    fn kicad_model_file(&self, name: &str) -> Result<Vec<u8>, LibraryError> {
        self.library.kicad_model_file(name)
    }
}

fn is_own(source: &Option<LibraryRef>, name: &LibraryRef) -> bool {
    name.library == LibraryRef::OWN && source.as_ref() == Some(name)
}

/// One that the model needs and the symbol does not have.
fn missing_pin<'m>(symbol: &Symbol, model: &'m PartModel) -> Option<&'m String> {
    let numbers: BTreeSet<&String> = symbol.pins().map(|pin| &pin.number).collect();
    model.copies.iter().flat_map(|copy| copy.values()).find(|number| !numbers.contains(number))
}

/// What brings new parts into the project. Everything that names them does so by their source, so a second part with
/// the same one is refused (A245).
pub fn new_own_parts(
    project: &Project,
    symbols: Vec<Symbol>,
    footprints: Vec<Footprint>,
) -> Result<Vec<Command>, SessionError> {
    let mut shelf = Shelf::new(project.catalog());
    for symbol in symbols {
        is_free(shelf.catalog().symbols.iter().map(|known| &known.source), &symbol.source)?;
        shelf.take_symbol(symbol);
    }
    for footprint in footprints {
        is_free(shelf.catalog().footprints.iter().map(|known| &known.source), &footprint.source)?;
        shelf.take_footprint(footprint);
    }
    let footprints = shelf.new_footprints().iter().map(Arc::clone).map(|footprint| Command::AddFootprint { footprint });
    let symbols = shelf.new_symbols().iter().map(Arc::clone).map(|symbol| Command::AddSymbol { symbol });
    Ok(footprints.chain(symbols).collect())
}

fn is_free<'k>(
    mut known: impl Iterator<Item = &'k Option<LibraryRef>>,
    source: &Option<LibraryRef>,
) -> Result<(), SessionError> {
    match source {
        Some(name) if known.any(|known| known.as_ref() == Some(name)) => Err(SessionError::new(
            ErrorCode::InvalidArgs,
            format!("the project has a part {name} already. Correct that one, or choose another name"),
        )),
        _ => Ok(()),
    }
}
