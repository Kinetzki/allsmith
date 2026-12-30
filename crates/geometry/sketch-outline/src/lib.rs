//! Finds the closed outlines and paths that a sketch's curves form. Nothing here performs I/O.
//!
//! The geometry worker builds solids from them and boards take their edge from them, so both agree on what a sketch
//! encloses.

mod bounds;
mod chains;
mod corners;
mod crossing;
mod curves;
mod cutting;
mod error;
mod inside;
mod meeting;
mod outline;
mod path;
pub mod points;
mod regions;
mod segment;
#[cfg(test)]
mod tests;

pub use chains::{Chain, connect};
pub use curves::{Curve, check, free_points, line};
pub use error::SketchError;
pub use outline::{cut_lines, outline, profile};
pub use path::{Path, path};
pub use points::SAME_POINT;
pub use regions::{Loop, Region};
pub use segment::{Segment, SegmentKind, range};
