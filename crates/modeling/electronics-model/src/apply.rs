//! Carries edits out. A document is never changed in place: the result is a new one, or an error.

mod accepted;
mod board;
mod circuit;
mod copper;
mod items;
mod nets;
mod page;

pub use board::{BoardEditor, edited_board};
pub use circuit::{CircuitEditor, edited_circuit};

pub use crate::corrections::{Renumbered, corrected_footprint, corrected_symbol};
