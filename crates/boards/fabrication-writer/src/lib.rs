//! Writes the files that manufacturers of boards need. Nothing here performs I/O.

mod aperture;
mod attributes;
mod bill;
mod contours;
mod cuts;
mod gerber;
mod holes;
mod jlcpcb;
mod job;
mod layers;
mod numbers;
mod package;
mod pads;
mod placements;
mod references;
mod zip;

pub use jlcpcb::{JlcpcbCopper, JlcpcbKind, JlcpcbOrder, JlcpcbPart, Weight, jlcpcb, jlcpcb_kinds};
pub use package::{FabricationError, package};
