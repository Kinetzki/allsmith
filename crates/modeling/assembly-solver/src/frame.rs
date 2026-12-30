//! Where on a part or board a joint attaches.

use allsmith_doc_model::{FrameRef, Point3};
use allsmith_kernel_proto::{CurveKind, SurfaceKind, Topology};
use allsmith_shape_refs::{ResolvedShape, resolve_in};
use glam::{DMat3, DQuat, DVec3};

use crate::pose::Pose;

/// The direction along which the two sides of a joint meet, in the coordinates of the member that has this side: the
/// normal of a flat face, the axis of a round one, the direction of an edge, or Z. `None` when there is no frame.
pub fn axis<'a>(at: &FrameRef, topology: impl FnOnce() -> Result<&'a Topology, String>) -> Option<Point3> {
    frame(at, topology).ok().map(|pose| (pose.rotation * DVec3::Z).to_array())
}

/// The frame in the member's own coordinates, or why there is none.
pub(crate) fn frame<'a>(
    at: &FrameRef,
    topology: impl FnOnce() -> Result<&'a Topology, String>,
) -> Result<Pose, String> {
    let FrameRef::Shape { shape } = at else { return Ok(Pose::IDENTITY) };
    frame_of(resolve_in(shape, topology()?).map_err(|error| error.to_string())?)
}

pub(crate) fn frame_of(shape: ResolvedShape<'_>) -> Result<Pose, String> {
    match shape {
        ResolvedShape::Face(face) => match face.surface {
            SurfaceKind::Plane | SurfaceKind::Cylinder | SurfaceKind::Cone | SurfaceKind::Torus => {
                pose(face.origin, face.direction, face.x_direction)
            }
            SurfaceKind::Sphere | SurfaceKind::Other => Err("the face has no axis or normal to align with".to_owned()),
        },
        ResolvedShape::Edge(edge) => match edge.curve {
            CurveKind::Line | CurveKind::Circle => pose(edge.origin, edge.direction, edge.x_direction),
            CurveKind::Other => Err("the edge is neither straight nor round".to_owned()),
        },
    }
}

/// Makes the axes exactly perpendicular, because the worker's are only nearly so.
fn pose(origin: Point3, z: Point3, x: Point3) -> Result<Pose, String> {
    let axes = DVec3::from_array(z).try_normalize().and_then(|z| {
        let x = DVec3::from_array(x).reject_from_normalized(z).try_normalize()?;
        Some(DMat3::from_cols(x, z.cross(x), z))
    });
    let rotation = DQuat::from_mat3(&axes.ok_or("the shape has no clear direction")?);
    Ok(Pose { rotation, translation: DVec3::from_array(origin) })
}
