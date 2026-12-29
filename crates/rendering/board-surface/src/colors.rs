//! What a finished board looks like (A518), in sRGB.

/// Solder mask on the bare board.
pub const GREEN: [u8; 3] = [16, 92, 50];
/// Solder mask with copper below it.
pub const GREEN_ON_COPPER: [u8; 3] = [38, 134, 74];
/// In openings and on the walls of plated holes.
pub const BARE_COPPER: [u8; 3] = [222, 178, 88];
/// The board itself, in openings, at its edge and on the walls of holes without copper.
pub const BOARD: [u8; 3] = [128, 116, 72];
pub const PRINTING: [u8; 3] = [240, 240, 236];
/// The hole of a via that is not covered.
pub const HOLE: [u8; 3] = [40, 34, 24];
