//! Checks on whole documents, used when they are read, and on single items, for edits and for readers of other
//! programs' files, which leave out what a document cannot hold.
//!
//! What a document refers to in others is not looked at: such a link may be broken, and is then listed as a
//! problem instead (A168).

mod accepted;
mod board;
mod circuit;
mod links;
mod parts;
mod simulation;
mod tangle;
mod values;

pub(crate) use accepted::accepted_problem;
pub use board::{area, board, board_drawing, board_text, loose_footprint, net_class, track, via};
pub(crate) use board::{copper_thickness, counts_of_board, layers, openings, outline, placement, rules};
pub use circuit::{circuit, label, page_text, supply, wire};
pub(crate) use circuit::{component, counts_of_page, page, page_title, pin_use};
pub use links::{BrokenLink, LinkOwner, board_links, broken_board_links, broken_circuit_links, circuit_links};
pub(crate) use parts::shape_place;
pub use parts::{footprint, shape_origin, symbol};
pub use simulation::simulation_model;
pub(crate) use values::{at_most, net};
