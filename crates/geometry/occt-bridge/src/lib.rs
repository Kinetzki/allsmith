//! OCCT calls that return errors instead of throwing.
//!
//! Shapes number their faces and edges from 0. Every operation that builds a shape also says
//! where each face came from, so callers can carry their own data across it.

mod error;
mod exchange;
mod ffi;
mod modeling;
mod process;
mod shape;
mod view;

pub use error::OcctError;
pub use exchange::{StepContent, read_step, write_step};
pub use ffi::bridge::{
    BooleanKind, CurveType, EdgeData, FaceData, Frame, Loop, Measures, MeshData, Origin, Range, Region, Relation,
    Segment, SegmentKind, SurfaceType,
};
pub use modeling::{
    Built, Profile, boolean, chamfer, compound, extrude, fillet, loft, path, profile, revolve, shell, sweep,
    transformed, unify,
};
pub use process::prepare_process;
pub use shape::{PlacedShape, Shape};
pub use view::{View, outline, project};
