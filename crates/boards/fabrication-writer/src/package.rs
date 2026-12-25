use allsmith_electronics_state::{BoardState, CircuitState, Outline, PlacedFootprint};
use thiserror::Error;

use crate::{bill, holes, layers, placements, zip::zip};

#[derive(Debug, Clone, PartialEq, Error)]
pub enum FabricationError {
    #[error("the board has no outline: {reason}")]
    NoOutline { reason: String },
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
    let (edge, cutouts) = match &board.outline {
        Outline::Missing { reason } => return Err(FabricationError::NoOutline { reason: reason.clone() }),
        Outline::Closed { edge, cutouts } => (edge, cutouts),
    };
    let on_board: Vec<&PlacedFootprint> =
        board.footprints.iter().map(AsRef::as_ref).filter(|footprint| footprint.is_placed).collect();
    let mut files = layers::files(&board.board, &on_board, &board.areas);
    files.push(layers::profile(edge, cutouts));
    files.extend(holes::files(&board.board, &on_board));
    files.push(placements::file(&on_board));
    files.push(bill::file(board, circuit));
    let name = file_name(&board.board.name);
    zip(files.into_iter().map(|file| File { name: format!("{name}-{}", file.name), ..file }))
}

/// Only letters, digits, dashes and underscores, which every program and file system takes.
fn file_name(board: &str) -> String {
    let is_plain = |letter: char| letter.is_ascii_alphanumeric() || letter == '-' || letter == '_';
    board.chars().map(|letter| if is_plain(letter) { letter } else { '_' }).collect()
}
