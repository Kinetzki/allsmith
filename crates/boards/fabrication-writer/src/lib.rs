//! Writes the files that manufacturers of boards need. Nothing here performs I/O.

mod aperture;
mod attributes;
mod bill;
mod contours;
mod csv;
mod cuts;
mod gerber;
mod holes;
mod layers;
mod numbers;
mod package;
mod pads;
mod placements;
mod references;
mod zip;

pub use package::{FabricationError, package};
