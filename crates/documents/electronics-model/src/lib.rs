//! Circuits, boards, symbols and footprints as documents, their edits, and the shapes they describe.
//!
//! Inside, lengths are whole nanometres and y points up. Files, tools and fields speak millimetres.
//! Nothing here performs I/O.

pub mod apply;
pub mod check;
pub mod files;
pub mod limits;
#[cfg(feature = "testing")]
pub mod testing;

mod accepted;
mod board;
mod captions;
mod circuit;
mod copper_thickness;
mod corrections;
mod edits;
mod footprint;
mod geometry;
mod layers;
mod lookup;
mod motion;
mod names;
mod openings;
mod pad;
mod quantity;
mod rules;
mod shelf;
mod simulation_model;
mod symbol;
mod test_setup;
mod text;
mod text_form;

pub use accepted::AcceptedProblem;
pub use allsmith_ids::*;
pub use allsmith_stroke_font::{Horizontal, Vertical};
pub use board::*;
pub use captions::Caption;
pub use circuit::*;
pub use copper_thickness::CopperThickness;
pub use corrections::{FootprintEdit, PadRow, PinRow, SymbolEdit};
pub use edits::{BoardEdit, CircuitEdit, CopperIds, LoosePad};
pub use footprint::*;
pub use geometry::*;
pub use layers::{CopperLayer, Layer, LayerSet, NotALayer, Side};
pub use lookup::Catalog;
pub use motion::Motion;
pub use names::{LibraryRef, NetName, NotALibraryRef, is_ground, reading_order};
pub use openings::Opening;
pub use pad::*;
pub use quantity::{NotFinite, Passive, Quantity};
pub use rules::*;
pub use shelf::Shelf;
pub use simulation_model::*;
pub use symbol::*;
pub use test_setup::*;
pub use text::{TextPlace, TextStyle};
