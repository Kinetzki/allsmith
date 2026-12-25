//! What the readers of single items share.

use super::{nets::Nets, setup::Setup};
use crate::left_out::LeftOuts;

/// Listed for everything that KiCad can lock against changes and allsmith cannot.
pub const LOCKS: &str = "locks of anything but footprints";

pub struct Common {
    /// Whether allsmith wrote the file. The library that a footprint names there is the one of the project.
    pub is_ours: bool,
    pub setup: Setup,
    pub copper_layers: u8,
    pub nets: Nets,
    pub left_out: LeftOuts,
}
