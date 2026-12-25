use std::path::Path;

use allsmith_electronics_model::Symbol;
use allsmith_kicad_format::{LibraryPart, Source, SymbolFile, Symbols, read_symbol_files, split_symbols};

use super::{
    Problems, all, count_numbers,
    folders::{Found, TextFile, list},
};
use crate::packed::{NewItem, NewLibrary};

pub fn libraries(folder: &Path) -> Result<Vec<NewLibrary>, Problems> {
    let files = list(folder, "kicad_sym")?.into_iter().map(|file| read_library(file.name.clone(), vec![file]));
    let folders = list(folder, "kicad_symdir")?.into_iter();
    let folders = folders.map(|Found { name, path }| read_library(name, list(&path, "kicad_sym")?));
    let libraries = all(files.chain(folders))?;
    if libraries.is_empty() {
        return Err(Problems::one(format!("{}: there are no symbols", folder.display())));
    }
    Ok(libraries)
}

fn read_library(name: String, files: Vec<Found>) -> Result<NewLibrary, Problems> {
    let files = all(files.into_iter().map(TextFile::read))?;
    let sources: Vec<Source<'_>> = files.iter().map(TextFile::source).collect();
    let originals = parts(read_symbol_files(&sources))?;
    let symbols: Vec<SymbolFile> = all(sources.into_iter().map(split_symbols))?.concat();
    let sources: Vec<Source<'_>> = symbols.iter().map(|file| Source { file: &file.name, text: &file.text }).collect();
    let shortened = parts(read_symbol_files(&sources))?;
    let items = originals.into_iter().zip(shortened).zip(symbols);
    let items = all(items.map(|((original, shortened), file)| item(&name, original, shortened, file)))?;
    Ok(NewLibrary { name, items })
}

fn parts(symbols: Symbols) -> Result<Vec<LibraryPart<Symbol>>, Problems> {
    all(symbols.into_iter().map(|symbol| symbol.map(|reading| reading.item)))
}

fn item(
    library: &str,
    LibraryPart { part, keywords }: LibraryPart<Symbol>,
    shortened: LibraryPart<Symbol>,
    file: SymbolFile,
) -> Result<NewItem, Problems> {
    // The id is new with every reading.
    if part != (Symbol { id: part.id, ..shortened.part }) || keywords != shortened.keywords {
        return Err(Problems::one(format!("{library}:{}: the shortened text reads differently", part.name)));
    }
    Ok(NewItem {
        pins: count_numbers(part.pins().map(|pin| &pin.number)),
        name: part.name,
        description: part.description,
        keywords,
        parent: file.parent,
        text: file.text,
    })
}
