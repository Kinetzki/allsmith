//! Fills copper areas after everything else on a board has got its room, by KiCad's rules (A133). Nothing here
//! performs I/O.

mod carve;
mod contours;
mod fill;
mod islands;
mod job;
mod spokes;

use std::sync::Arc;

use allsmith_copper_geometry::Copper;
use allsmith_electronics_model::Board;
use allsmith_electronics_state::{Outline, PlacedFootprint};

pub use fill::fill;

/// What the areas of a board depend on.
#[derive(Debug, Clone, Copy)]
pub struct Ground<'a> {
    pub board: &'a Board,
    pub outline: &'a Outline,
    pub footprints: &'a [Arc<PlacedFootprint>],
    /// Of everything on the board. Filled areas in it do not count.
    pub copper: &'a Copper,
}
