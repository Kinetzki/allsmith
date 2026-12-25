//! The symbols of a schematic, each once however many sheets and files have a copy of it.

use std::{collections::BTreeMap, sync::Arc};

use allsmith_electronics_model::{Catalog, LibraryRef, Shelf, Symbol, check};

use super::{copies::Copy, file::SheetFile, placed::PlacedSymbol};
use crate::{KicadError, reader::shortened};

/// Beyond it, telling them apart takes too long. No project of KiCad comes near.
const MAX_SYMBOLS: usize = 1_000;

/// What a placed symbol names: its file, the name of the copy there, the body and the library.
type Key<'a> = (&'a str, &'a str, u32, &'a str);

/// The symbol and the copy that it was made from, or why there is none.
type Found<'a> = Result<(Arc<Symbol>, &'a Copy), String>;

pub(super) struct Stock<'a> {
    shelf: Shelf,
    known: BTreeMap<Key<'a>, Found<'a>>,
}

impl<'a> Stock<'a> {
    pub fn new() -> Self {
        Self { shelf: Shelf::new(Catalog { symbols: &[], footprints: &[] }), known: BTreeMap::new() }
    }

    pub fn symbol(&mut self, file: &'a SheetFile, placed: &'a PlacedSymbol) -> Result<Found<'a>, KicadError> {
        let key: Key = (&file.name, &placed.copy, placed.body_style, &placed.library);
        if let Some(known) = self.known.get(&key) {
            return Ok(known.clone());
        }
        let copy = file.copies.get(&(placed.copy.clone(), placed.body_style));
        let copy = copy.ok_or_else(|| "symbols of which the file has no copy".to_owned());
        let found = copy.and_then(|copy| Ok((self.shelf.take_symbol(called(copy, placed, file)?), copy)));
        if self.shelf.new_symbols().len() > MAX_SYMBOLS {
            let reason = format!("the schematic has more than {MAX_SYMBOLS} different symbols");
            return Err(KicadError::Unreadable { file: file.name.clone(), line: placed.origin.line, reason });
        }
        self.known.insert(key, found.clone());
        Ok(found)
    }

    pub fn into_symbols(self) -> impl Iterator<Item = Symbol> {
        let symbols: Vec<Arc<Symbol>> = self.shelf.new_symbols().to_vec();
        symbols.into_iter().map(Arc::unwrap_or_clone)
    }
}

/// The copy under the name that the symbol has in its library. In a file of ours that is the library of the project, and
/// the one that the symbol was copied from stands in its keywords.
fn called(copy: &Copy, placed: &PlacedSymbol, file: &SheetFile) -> Result<Symbol, String> {
    let symbol = copy.symbol.as_ref().map_err(String::clone)?;
    let library: Option<LibraryRef> = placed.library.parse().ok();
    let name = library.as_ref().map_or_else(|| placed.library.clone(), |library| library.name.clone());
    let source = symbol.source.clone().or(library.filter(|_| !file.is_ours));
    let symbol = Symbol { name, source, ..symbol.clone() };
    check::symbol(&symbol).map_err(|reason| format!("symbol `{}`: {reason}", shortened(&symbol.name)))?;
    Ok(symbol)
}
