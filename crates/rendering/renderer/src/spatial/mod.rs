//! Search structures that find triangles and edges near a line of sight.

mod bounds;
mod edge_index;
mod face_index;
mod hierarchy;
mod sight;

pub(crate) use bounds::Bounds;
pub(crate) use edge_index::{EdgeIndex, Segment, segments};
pub(crate) use face_index::{FaceIndex, SurfaceHit};
pub(crate) use hierarchy::Hierarchy;
pub(crate) use sight::Sight;
