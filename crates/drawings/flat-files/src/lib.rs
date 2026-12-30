//! Files for laser cutters and 3D printers, and what other programs have drawn as DXF.

mod curve;
mod cutting;
pub mod dxf;
mod printing;
mod reading;

pub use curve::{Curve, Point};
pub use cutting::{CutOut, NotCut, cutting};
pub use printing::{NotPrinted, ToPrint, printing};
pub use reading::{FlatFile, Kind, LeftOut, MAX_CURVES, MAX_FILE_BYTES, NotRead, Unit, read};

/// How far the lines that stand for another curve may be from it, in millimetres (A767, A768).
pub const WITHIN: f64 = 0.01;

/// Ends that are this close, in millimetres, are one corner (A768).
const SAME_CORNER: f64 = 0.02;
