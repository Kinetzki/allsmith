//! Writes a board for the automatic router and reads back what it laid. Nothing here performs I/O.
//!
//! The router is Freerouting. Its files have Specctra's formats, DSN for a board and SES for a result.

mod classes;
mod components;
mod contents;
mod distances;
mod grid;
mod ground;
mod keepouts;
mod labels;
mod lists;
mod names;
mod nets;
mod padstacks;
mod planes;
mod read;
mod regions;
mod surfaces;
mod tokens;
mod write;

pub use names::Names;
pub use read::{BadResult, Routed, read};
pub use write::{RouterInput, WriteError, count_open, write};
