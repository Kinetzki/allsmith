//! The sizes of metric screws and of what belongs to them, in millimetres (A738).
//!
//! `docs/design/more-tools.sources.md` says where the numbers come from. Heads have their largest size by the norm, so
//! that nothing real needs more room than its model (A741).

mod holes;
mod standard;
mod table;

pub use holes::{HoleTop, ScrewFit, ScrewHead, ScrewHole, hole, holes};
pub use standard::StandardKind;
pub use table::SIZES;

/// A thread with everything that is made for it. What the norms do not have for it is missing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScrewSize {
    /// Such as `M3`.
    pub name: &'static str,
    /// Of the thread outside. A plain shank is as wide.
    pub diameter: f64,
    /// Of the coarse thread.
    pub pitch: f64,
    pub holes: ScrewHoles,
    /// ISO 4762.
    pub cap: SocketHead,
    /// ISO 7380-1.
    pub button: Option<ButtonHead>,
    /// ISO 10642. A cone of 90°, as wide as if its edge were sharp.
    pub countersunk: Option<SocketHead>,
    /// ISO 4017.
    pub hexagon: Hexagon,
    /// ISO 4032.
    pub nut: Hexagon,
    /// ISO 7089.
    pub washer: Washer,
    /// For the head of a cap screw without a washer, by DIN 974-1.
    pub counterbore: Counterbore,
    /// How wide a cone of 90° has to be for a countersunk screw, by DIN 74.
    pub countersink: Option<f64>,
    pub insert: Option<Insert>,
    /// How wide a hexagonal standoff is across its flats.
    pub standoff: Option<f64>,
}

impl ScrewSize {
    /// By its name, however that is capitalized.
    pub fn named(name: &str) -> Option<&'static Self> {
        SIZES.iter().find(|size| size.name.eq_ignore_ascii_case(name.trim()))
    }

    /// Such as `M3x0.5`.
    pub fn thread(&self) -> String {
        format!("{}x{}", self.name, self.pitch)
    }
}

/// The diameters of holes by ISO 273, and of the one into which the thread is cut.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScrewHoles {
    pub fine: f64,
    pub medium: f64,
    pub coarse: f64,
    pub thread: f64,
}

/// A round head. It is flat around its hexagon.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ButtonHead {
    pub head: SocketHead,
    /// The diameter of the flat.
    pub flat: f64,
}

/// A head with a hexagon in it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SocketHead {
    pub diameter: f64,
    pub height: f64,
    /// The size of the key.
    pub socket: f64,
    pub socket_depth: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hexagon {
    /// Across the flats.
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Washer {
    pub hole: f64,
    pub diameter: f64,
    pub thickness: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Counterbore {
    pub diameter: f64,
    pub depth: f64,
}

/// A piece of brass with a thread that is melted into plastic.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Insert {
    pub diameter: f64,
    pub length: f64,
    /// The hole that it is melted into.
    pub hole: f64,
    /// The thinnest wall around that hole.
    pub wall: f64,
}
