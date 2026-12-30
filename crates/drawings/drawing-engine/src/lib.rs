//! Derives 2D views and dimension values from the current model.
//!
//! Each view takes one kernel call. Where a view sits, its hatching and its dimensions are
//! worked out here. Nothing is stored: every render starts from the current model.

mod annotate;
mod cutting_line;
mod dimension;
mod hatch;
mod measure;
mod number;
mod placement;
mod projection;
mod render;
mod text;
mod view_frame;
mod view_plan;

pub use render::{ModelSource, PlacedPart, render};
