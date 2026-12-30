//! Search structures that find triangles and edges near a line of sight.

mod bounds;
mod edge_index;
mod face_index;
mod hierarchy;
mod plane;
mod runs;
mod sight;

pub(crate) use bounds::Bounds;
pub(crate) use edge_index::{EdgeIndex, segments};
pub(crate) use face_index::{FaceIndex, SurfaceHit};
pub(crate) use hierarchy::Hierarchy;
pub(crate) use plane::{Plane, Rest};
pub(crate) use runs::Runs;
pub(crate) use sight::Sight;
