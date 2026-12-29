//! Reads boards.

mod area;
mod brackets;
mod closing;
mod common;
mod complete;
mod contents;
mod drawing;
pub(crate) mod flip;
mod footprint;
mod items;
mod layers;
mod likeness;
mod nets;
mod origin;
mod places;
mod refusals;
mod setup;
pub(crate) mod shapes;
mod share;
pub(crate) mod stackup;
mod text;
mod track;
mod variables;
mod via;

use std::collections::BTreeMap;

use allsmith_electronics_model::{Board, Footprint, LibraryRef, LooseId};

use crate::{
    KicadError, Reading, Source,
    reader::Reader,
    settings::Settings,
    version::{BOARDS, Header},
};
use contents::Contents;
pub(crate) use footprint::NO_VALUE;
pub(crate) use likeness::is_same;

pub(crate) struct BoardFile {
    /// Its footprints are all loose: only the schematic knows which of them stand for components.
    pub board: Board,
    /// Those that are used, each once.
    pub footprints: Vec<Footprint>,
    pub links: BTreeMap<LooseId, Link>,
}

/// What a footprint says about the component it stands for.
pub(crate) struct Link {
    /// The ids of its sheets and of one of its units, such as `/1a2b…/3c4d…`. Empty when it names none.
    pub path: String,
    /// KiCad's mark for a footprint that no schematic has on purpose.
    pub only_on_board: bool,
    /// The footprint in its library, which is not always the one that it was copied from.
    pub library: Option<LibraryRef>,
}

pub(crate) fn read(source: Source<'_>, settings: &Settings) -> Result<Reading<BoardFile>, KicadError> {
    let text = brackets::completed(source.text);
    let mut reader = Reader::new(Source { text: &text, ..source })?;
    let Some(mut root) = reader.root(&["kicad_pcb"])? else {
        let reason = "this is not a board of KiCad".to_owned();
        return Err(KicadError::Unreadable { file: source.file.to_owned(), line: 1, reason });
    };
    let mut contents = Contents::new(settings);
    let mut header = Header::default();
    while let Some(mut list) = root.next_list()? {
        if !header.takes(&mut list)? {
            let format = header.check(&BOARDS, source.file)?;
            contents.common.is_ours = header.is_ours;
            contents.read(&mut list, format)?;
        }
    }
    root.check_end()?;
    header.check(&BOARDS, source.file)?;
    Ok(complete::complete(contents, settings, source.file))
}
