use allsmith_electronics_state::{BoardState, CircuitState, PlacedFootprint};
use thiserror::Error;

use crate::{
    bill,
    holes::{self, Slots},
    layers, placements,
    zip::zip,
};

#[derive(Debug, Clone, PartialEq, Error)]
pub enum FabricationError {
    #[error("the board has no outline: {reason}")]
    NoOutline { reason: String },
    #[error("{reference} has the JLCPCB turn {written:?}, which is not an angle in degrees")]
    NotATurn { reference: String, written: String },
    #[error("the files could not be packed: {0}")]
    Packing(String),
}

/// One file of the package. The name comes after that of the board.
pub struct File {
    pub name: String,
    pub content: String,
}

/// One zip file with everything (A156). The same state always gives the same bytes.
///
/// Components without a place on the board are only in the bill of materials. The state has to be settled, because its
/// areas are among the copper.
pub fn package(board: &BoardState, circuit: Option<&CircuitState>) -> Result<Vec<u8>, FabricationError> {
    let on_board = on_board(board);
    let mut files = layers::files(board, &on_board, |_| "gbr".to_owned())?;
    files.extend(holes::files(&board.board, &on_board, Slots::Routed));
    files.push(placements::file(&on_board));
    files.push(bill::file(board, circuit));
    packed(board, files)
}

/// What has a place there.
pub fn on_board(board: &BoardState) -> Vec<&PlacedFootprint> {
    board.footprints.iter().map(AsRef::as_ref).filter(|footprint| footprint.is_placed).collect()
}

/// One zip file, in which all names begin with that of the board.
pub fn packed(board: &BoardState, files: Vec<File>) -> Result<Vec<u8>, FabricationError> {
    let name = file_name(&board.board.name);
    zip(files.into_iter().map(|file| File { name: format!("{name}-{}", file.name), ..file }))
}

/// Only letters, digits, dashes and underscores, which every program and file system takes.
fn file_name(board: &str) -> String {
    let is_plain = |letter: char| letter.is_ascii_alphanumeric() || letter == '-' || letter == '_';
    board.chars().map(|letter| if is_plain(letter) { letter } else { '_' }).collect()
}
