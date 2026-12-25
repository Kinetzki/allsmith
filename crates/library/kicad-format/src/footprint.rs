//! Footprints.

pub(crate) mod contents;
mod drawing;
pub(crate) mod keepout;
mod model;
pub(crate) mod pad;
mod pad_rules;
mod pad_shape;
pub(crate) mod text;

use allsmith_electronics_model::Footprint;

use crate::{
    KicadError, LibraryPart, Reading, Source,
    measures::Editor,
    reader::Reader,
    version::{self, Header},
};
use contents::Contents;

const EDITOR: Editor = Editor::Footprints;

pub(crate) fn read(source: Source<'_>) -> Result<Reading<LibraryPart<Footprint>>, KicadError> {
    let mut reader = Reader::new(source)?;
    let Some(mut root) = reader.root(&["footprint", "module"])? else {
        let reason = "this is not a footprint of KiCad".to_owned();
        return Err(KicadError::Unreadable { file: source.file.to_owned(), line: 1, reason });
    };
    if root.name() == "module" {
        return Err(KicadError::Version { file: source.file.to_owned(), found: "5 or older".to_owned() });
    }
    let mut contents = Contents::new(root.word()?.item_name(), &str::to_owned);
    let mut header = Header::default();
    while let Some(mut list) = root.next_list()? {
        if !header.takes(&mut list)? {
            let format = header.check(&version::FOOTPRINTS, source.file)?;
            contents.read(&mut list, format)?;
        }
    }
    root.check_end()?;
    header.check(&version::FOOTPRINTS, source.file)?;
    contents.complete(&root)
}
