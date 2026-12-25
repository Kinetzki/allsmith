//! Takes over single symbols and footprints from files of KiCad (D46, A185).

use std::path::Path;

use allsmith_doc_model::DocError;
use allsmith_electronics_model::{Footprint, LibraryRef, Symbol};
use allsmith_kicad_format::{KicadError, LeftOut, LibraryPart, Reading, Source, read_footprint, read_symbols};
use serde::Serialize;
use serde_json::json;
use ts_rs::TS;

use crate::{
    Actor, ChangeOutcome, ErrorCode, Session, SessionError, electronic_parts::new_own_parts,
    error_mapping::while_importing, exchange::scope, session::logged,
};

/// Whole libraries do not belong into a project (A245).
const MAX_SYMBOLS: usize = 100;

/// What came from a file with symbols or a footprint. The names are those that components are given.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct ImportedParts {
    pub outcome: ChangeOutcome,
    pub symbols: Vec<LibraryRef>,
    pub footprints: Vec<LibraryRef>,
    pub left_out: Vec<LeftOut>,
}

#[derive(Clone, Copy)]
enum PartFile {
    Symbols,
    Footprint,
}

impl PartFile {
    fn of(path: &Path) -> Option<Self> {
        let ending = path.extension()?;
        let kinds = [("kicad_sym", Self::Symbols), ("kicad_mod", Self::Footprint)];
        kinds.into_iter().find(|(known, _)| ending.eq_ignore_ascii_case(known)).map(|(_, kind)| kind)
    }
}

/// Whether a file of KiCad is one for `import_parts` and not a project.
pub fn is_part_file(path: &Path) -> bool {
    PartFile::of(path).is_some()
}

impl Session {
    /// Adds the symbols or the footprint of one file to the project, all in one step.
    pub fn import_parts(
        &self,
        actor: Actor,
        base_revision: Option<u64>,
        path: &Path,
    ) -> Result<ImportedParts, SessionError> {
        logged(actor, "import parts", || {
            let kind = PartFile::of(path).ok_or_else(|| {
                let message = "a symbol of KiCad comes from a .kicad_sym file, a footprint from a .kicad_mod file";
                SessionError::new(ErrorCode::InvalidArgs, message).with_details(json!({ "field": "path" }))
            })?;
            let mut writer = self.begin(actor, base_revision)?;
            let bytes = self.repository.read_external(path, scope(actor)).map_err(while_importing)?;
            let file = path.file_name().unwrap_or_default().to_string_lossy();
            let reason = || "it is not text in UTF-8".to_owned();
            let not_text = |_| KicadError::Unreadable { file: file.to_string(), line: 1, reason: reason() };
            let source = Source { file: &file, text: std::str::from_utf8(&bytes).map_err(not_text)? };
            let (Read { symbols, footprints, left_out }, label) = match kind {
                PartFile::Symbols => (symbols(source)?, "Import symbols"),
                PartFile::Footprint => (footprint(source)?, "Import footprint"),
            };
            let names = |sources: Vec<&Option<LibraryRef>>| sources.into_iter().flatten().cloned().collect();
            let (symbol_names, footprint_names) = (
                names(symbols.iter().map(|symbol| &symbol.source).collect()),
                names(footprints.iter().map(|footprint| &footprint.source).collect()),
            );
            let commands = new_own_parts(&writer.model.project, symbols, footprints)?;
            let outcome = self.change(&mut writer, actor, &commands, Some(label.to_owned()))?;
            Ok(ImportedParts { outcome, symbols: symbol_names, footprints: footprint_names, left_out })
        })
    }
}

#[derive(Default)]
struct Read {
    symbols: Vec<Symbol>,
    footprints: Vec<Footprint>,
    left_out: Vec<LeftOut>,
}

/// One that cannot be read refuses the file, because whoever imports it wants to have it complete.
fn symbols(source: Source<'_>) -> Result<Read, SessionError> {
    let found = read_symbols(source)?;
    if found.is_empty() {
        let message = format!("{} has no symbol in it", source.file);
        return Err(SessionError::new(ErrorCode::NotFound, message));
    }
    if found.len() > MAX_SYMBOLS {
        return Err(DocError::LimitReached { what: "symbols from one file", limit: MAX_SYMBOLS }.into());
    }
    let mut read = Read::default();
    for symbol in found {
        let Reading { item: LibraryPart { part, .. }, left_out } = symbol?;
        read.symbols.push(Symbol { source: Some(LibraryRef::own(&part.name)), ..part });
        read.left_out.extend(left_out);
    }
    Ok(read)
}

fn footprint(source: Source<'_>) -> Result<Read, SessionError> {
    let Reading { item: LibraryPart { part, .. }, left_out } = read_footprint(source)?;
    let footprint = Footprint { source: Some(LibraryRef::own(&part.name)), ..part };
    Ok(Read { footprints: vec![footprint], left_out, ..Read::default() })
}
