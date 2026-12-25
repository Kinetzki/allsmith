//! Files made small for keeping: one symbol or footprint each, with no more blanks than they need and without ids.

use crate::{KicadError, Source, reader::Reader};

/// What changes nothing about a symbol or footprint.
const DISPENSABLE: [&str; 4] = ["uuid", "tstamp", "generator", "generator_version"];

/// One symbol of a library as a file of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolFile {
    pub name: String,
    /// The one it is derived from. It can be read only together with that one's file.
    pub parent: Option<String>,
    pub text: String,
}

/// The list with this name that a text begins with.
pub(crate) fn compact(source: Source<'_>, name: &str) -> Result<String, KicadError> {
    let mut reader = Reader::new(source)?;
    let Some(mut root) = reader.root(&[name])? else {
        let reason = format!("it does not begin with `({name}`");
        return Err(KicadError::Unreadable { file: source.file.to_owned(), line: 1, reason });
    };
    let text = root.copied(&DISPENSABLE)?;
    root.check_end()?;
    Ok(text)
}
