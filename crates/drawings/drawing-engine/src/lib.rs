//! Derives 2D views and dimension values from the current model.
//!
//! Each view takes one kernel call, and one more when its parts have numbers. Where a view sits, its
//! hatching and everything written beside it are worked out here. Nothing is stored: every render starts
//! from the current model.

mod annotate;
mod area;
mod cutting_line;
mod dimension;
mod hatch;
mod measure;
mod notes;
mod number;
mod part_numbers;
mod parts_list;
mod placement;
mod pointing;
mod projection;
mod render;
mod room;
mod text;
mod view_frame;
mod view_plan;

pub use render::{ListedPart, ModelSource, PlacedPart, render};
