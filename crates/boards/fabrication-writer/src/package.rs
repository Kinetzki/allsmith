use allsmith_electronics_model::{Board, Point};
use allsmith_electronics_state::{BoardState, CircuitState, Outline, PlacedFootprint};
use thiserror::Error;

use crate::{
    bill,
    holes::{self, Slots},
    job, layers, placements,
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
    /// Nothing for a list.
    pub shows: Option<Shows>,
}

/// What a picture or a drill file says about itself, in the words of the Gerber specification.
pub struct Shows {
    /// Such as `Copper,L1,Top`.
    pub function: String,
    /// Nothing for holes.
    pub polarity: Option<&'static str>,
    pub format: &'static str,
}

/// One zip file with everything (A156). The same state always gives the same bytes.
///
/// Components without a place on the board are only in the bill of materials. The state has to be settled, because its
/// areas are among the copper.
pub fn package(board: &BoardState, circuit: Option<&CircuitState>) -> Result<Vec<u8>, FabricationError> {
    let on_board = on_board(board);
    let mut files = layers::files(board, &on_board, |_| "gbr".to_owned())?;
    files.extend(holes::files(&board.board, &on_board, Slots::Routed));
    files.push(job::file(board, &files)?);
    files.push(placements::file(&on_board));
    files.push(bill::file(board, circuit));
    packed(board, files)
}

/// What has a place there.
pub fn on_board(board: &BoardState) -> Vec<&PlacedFootprint> {
    board.footprints.iter().map(AsRef::as_ref).filter(|footprint| footprint.is_placed).collect()
}

/// The edge of the board, and that of everything that is cut out of it.
pub fn outline(board: &BoardState) -> Result<(&[Point], &[Vec<Point>]), FabricationError> {
    match &board.outline {
        Outline::Missing { reason } => Err(FabricationError::NoOutline { reason: reason.clone() }),
        Outline::Closed { edge, cutouts } => Ok((edge, cutouts)),
    }
}

/// One zip file, in which all names begin with that of the board.
pub fn packed(board: &BoardState, files: Vec<File>) -> Result<Vec<u8>, FabricationError> {
    zip(files.into_iter().map(|file| File { name: packed_name(&board.board, &file.name), ..file }))
}

/// Of the board only letters, digits, dashes and underscores, which every program and file system takes.
pub fn packed_name(board: &Board, file: &str) -> String {
    let is_plain = |letter: char| letter.is_ascii_alphanumeric() || letter == '-' || letter == '_';
    let board: String = board.name.chars().map(|letter| if is_plain(letter) { letter } else { '_' }).collect();
    format!("{board}-{file}")
}
