//! Answers where copper lies, in whole nanometres. Nothing here performs I/O.

mod areas;
mod clearance;
mod collect;
mod copper;
mod covered;
mod distance;
mod groups;
mod holes;
mod lines;
mod net_ties;
mod region_map;
mod rings;
#[cfg(feature = "testing")]
pub mod testing;
mod union;

pub use clearance::{ClassClearances, Clearance};
pub use copper::{Copper, CopperShape};
pub use covered::covered;
pub use distance::distance;
pub use groups::{Group, Piece};
pub use holes::Hole;
pub use region_map::RegionMap;
pub use union::Union;
