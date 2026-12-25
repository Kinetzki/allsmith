//! Symbols and footprints for a project: the library, and parts that only the project has.

use std::{collections::BTreeSet, sync::Arc};

use allsmith_doc_model::{Command, Project};
use allsmith_electronics_model::{Footprint, LibraryRef, Shelf, Symbol};
use allsmith_part_library::{Entry, LibraryError, OwnPart, PartKind, PartSource, Query, SearchPage, ShapeError};

use crate::{Actor, ErrorCode, ProjectPart, Session, SessionError, Transaction, model::not_found};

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
}

fn is_own(source: &Option<LibraryRef>, name: &LibraryRef) -> bool {
    name.library == LibraryRef::OWN && source.as_ref() == Some(name)
}

impl Session {
    pub fn electronic_parts(&self) -> ElectronicParts<'_> {
        ElectronicParts::new(&self.snapshot().project, &*self.library)
    }
}

impl Session {
    /// Copies a part of the project into the user's own library, which agents only read (D51). A symbol takes its
    /// footprint along when nobody else could find that. Returns what is in the library now.
    pub fn add_to_library(
        &self,
        actor: Actor,
        part: ProjectPart,
        replace: bool,
    ) -> Result<Vec<LibraryRef>, SessionError> {
        if actor == Actor::Agent {
            return Err(SessionError::new(ErrorCode::NotAllowed, "only the user adds parts to their own library"));
        }
        let project = &self.snapshot().project;
        match part {
            ProjectPart::Footprint { footprint: id } => {
                let footprint = project.footprints.iter().find(|footprint| footprint.id == id);
                let footprint = footprint.ok_or_else(|| not_found("footprint", id))?;
                Ok(vec![self.library.add(OwnPart::Footprint(footprint), replace)?])
            }
            ProjectPart::Symbol { symbol: id } => {
                let symbol = project.symbols.iter().find(|symbol| symbol.id == id);
                let symbol = symbol.ok_or_else(|| not_found("symbol", id))?;
                let own = symbol.footprint.as_ref().filter(|name| self.library.footprint(name).is_err());
                let footprint =
                    own.and_then(|name| project.footprints.iter().find(|known| is_own(&known.source, name)));
                let mut added = vec![self.library.add(OwnPart::Symbol(symbol), replace)?];
                if let Some(footprint) = footprint {
                    added.push(self.library.add(OwnPart::Footprint(footprint), false)?);
                }
                Ok(added)
            }
        }
    }
}

impl Transaction<'_> {
    /// With what the transaction has changed so far.
    pub fn electronic_parts(&self) -> ElectronicParts<'_> {
        ElectronicParts::new(&self.model().project, &*self.session.library)
    }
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
