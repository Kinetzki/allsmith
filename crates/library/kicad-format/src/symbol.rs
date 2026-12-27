//! Libraries of symbols.

mod derived;
mod drawing;
mod pin;
mod raw;

use crate::{
    KicadError, Source, SymbolFile, Symbols,
    compact::compact,
    measures::Editor,
    reader::{List, Reader, Word, shortened},
    version::{self, Header},
};
use derived::Library;
pub(crate) use derived::prefix;
pub(crate) use pin::stands_for_others;
use raw::RawSymbol;

const EDITOR: Editor = Editor::Symbols;
/// Since this format `~` is a text like any other. Before, it stood for an empty one.
const TILDE_IS_TEXT: u32 = 20_250_318;

pub(crate) fn read_library(source: Source<'_>) -> Result<Symbols, KicadError> {
    Ok(Library::new(&each_symbol(source, RawSymbol::read)?).complete())
}

pub(crate) fn read_files(sources: &[Source<'_>]) -> Symbols {
    Library::new(&of_files(sources)).complete()
}

fn of_files<'a>(sources: &[Source<'a>]) -> Vec<Result<RawSymbol<'a>, KicadError>> {
    let of_file = |source: &Source<'a>| each_symbol(*source, RawSymbol::read).unwrap_or_else(|error| vec![Err(error)]);
    sources.iter().flat_map(of_file).collect()
}

pub(crate) fn split(source: Source<'_>) -> Result<Vec<SymbolFile>, KicadError> {
    let files = each_symbol(source, |list, format| {
        let RawSymbol { name, parent, .. } = RawSymbol::read(list, format)?;
        let symbol = compact(Source { file: source.file, text: list.text_so_far() }, "symbol")?;
        Ok(SymbolFile { name, parent, text: format!("(kicad_symbol_lib(version {format}){symbol})") })
    })?;
    files.into_iter().collect()
}

/// The copy that a schematic of this format keeps of a symbol. An error among the symbols is one that our model has
/// with it.
pub(crate) fn read_copy(list: &mut List<'_, '_>, format: u32) -> Result<Symbols, KicadError> {
    Ok(Library::new(&[Ok(RawSymbol::read(list, format)?)]).complete())
}

/// What `read` makes of each symbol and the format of the file.
fn each_symbol<'a, T>(
    source: Source<'a>,
    read: impl Fn(&mut List<'_, 'a>, u32) -> Result<T, KicadError>,
) -> Result<Vec<Result<T, KicadError>>, KicadError> {
    let mut reader = Reader::new(source)?;
    let Some(mut root) = reader.root(&["kicad_symbol_lib"])? else {
        return Err(not_a_library(source));
    };
    let mut header = Header::default();
    let mut symbols = Vec::new();
    while let Some(mut list) = root.next_list()? {
        if header.takes(&mut list)? {
            continue;
        }
        let format = header.check(&version::SYMBOLS, source.file)?;
        if list.name() != "symbol" {
            return Err(list.error(format!("`{}` does not belong into a symbol library", shortened(list.name()))));
        }
        // An error in the brackets themselves comes up again with the next list, and then ends the reading.
        symbols.push(read(&mut list, format));
    }
    root.check_end()?;
    header.check(&version::SYMBOLS, source.file)?;
    Ok(symbols)
}

fn not_a_library(source: Source<'_>) -> KicadError {
    let file = source.file.to_owned();
    if source.text.trim_start().starts_with("EESchema-LIBRARY") {
        return KicadError::Version { file, found: "5 or older".to_owned() };
    }
    KicadError::Unreadable { file, line: 1, reason: "this is not a symbol library of KiCad".to_owned() }
}

/// A text that somebody typed.
fn typed(word: Word<'_>, format: u32) -> String {
    if is_empty(word, format) { String::new() } else { word.text().into_owned() }
}

/// The same for the fields that every symbol has, of which KiCad cuts off the blanks at the ends.
fn typed_field(word: Word<'_>, format: u32) -> String {
    if is_empty(word, format) { String::new() } else { word.trimmed_text() }
}

fn is_empty(word: Word<'_>, format: u32) -> bool {
    format < TILDE_IS_TEXT && word.raw() == "~"
}
