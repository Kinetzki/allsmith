//! OCCT calls that return errors instead of throwing.
//!
//! Shapes number their faces and edges from 0. Every operation that builds a shape also says
//! where each face came from, so callers can carry their own data across it.

mod error;
mod exchange;
mod ffi;
mod meshed;
mod modeling;
mod process;
mod shape;
mod view;

pub use error::OcctError;
pub use exchange::{ColoredContent, StepContent, read_colored_step, read_step, write_step};
pub use ffi::bridge::{
    BodyPair, BooleanKind, Bounds, CurveType, Distance, EdgeData, FaceData, Frame, Loop, Measures, MeshData, MoreLines,
    Origin, Range, Region, Relation, RoundFace, Segment, SegmentKind, Spiral, Stretch, SurfaceType, ViewStretches,
};
pub use meshed::{Meshed, bounds, near_bodies, nearest, read_meshed, stored_mesh, write_meshed};
pub use modeling::{
    Built, Profile, boolean, chamfer, coil, compound, extrude, fillet, loft, path, profile, revolve, shell, sweep,
    transformed, uneven_chamfer, unify,
};
pub use process::prepare_process;
pub use shape::{PlacedShape, Shape};
pub use view::{View, outline, project, project_meshed};
