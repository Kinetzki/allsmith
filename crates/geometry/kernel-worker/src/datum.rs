//! Finds the planes and axes that features are placed on.

use allsmith_doc_model::{AxisRef, PlaneRef, Point3};
use allsmith_kernel_proto::{CurveKind, SurfaceKind};
use allsmith_occt_bridge::Frame;

use crate::{
    error::{Result, rejected},
    placement::on_plane,
    state::PartState,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Axis {
    pub origin: Point3,
    pub direction: Point3,
}

/// The sketch frame of a plane. X runs along the first letter of a principal plane and Y along
/// the second, so XZ faces -Y. An offset moves the plane along its normal.
pub fn plane(state: &PartState, plane: &PlaneRef) -> Result<Frame> {
    let principal = |offset: f64, x_direction: Point3, normal: Point3| {
        if !offset.is_finite() {
            return Err(rejected("the plane's offset is not a number"));
        }
        // Adding zero turns -0 into 0.
        Ok(Frame { origin: normal.map(|part| part * offset + 0.0), x_direction, normal })
    };
    match plane {
        PlaneRef::Xy { offset } => principal(*offset, [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
        PlaneRef::Xz { offset } => principal(*offset, [1.0, 0.0, 0.0], [0.0, -1.0, 0.0]),
        PlaneRef::Yz { offset } => principal(*offset, [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]),
        PlaneRef::Face { face } => {
            let found = state.find(face)?;
            let info = &state.topology()?.bodies[found.body].faces[found.shape];
            if info.surface != SurfaceKind::Plane {
                return Err(rejected("a plane needs a flat face"));
            }
            Ok(Frame { origin: info.origin, x_direction: info.x_direction, normal: info.direction })
        }
    }
}

pub fn axis(state: &PartState, axis: &AxisRef) -> Result<Axis> {
    let through_origin = |direction| Ok(Axis { origin: [0.0; 3], direction });
    match axis {
        AxisRef::X => through_origin([1.0, 0.0, 0.0]),
        AxisRef::Y => through_origin([0.0, 1.0, 0.0]),
        AxisRef::Z => through_origin([0.0, 0.0, 1.0]),
        AxisRef::SketchLine { sketch, line } => {
            let placed = state.sketch(*sketch)?;
            let line = allsmith_sketch_outline::line(&placed.sketch, *line);
            let (start, end) = line.ok_or_else(|| rejected("the axis is not a line of its sketch"))?;
            let start = on_plane(&placed.frame, start);
            let direction = (on_plane(&placed.frame, end) - start).try_normalize();
            let direction = direction.ok_or_else(|| rejected("the axis line has no length"))?;
            Ok(Axis { origin: start.to_array(), direction: direction.to_array() })
        }
        AxisRef::Edge { edge } => {
            let found = state.find(edge)?;
            let info = &state.topology()?.bodies[found.body].edges[found.shape];
            if info.curve == CurveKind::Other {
                return Err(rejected("an axis needs a straight or circular edge"));
            }
            Ok(Axis { origin: info.origin, direction: info.direction })
        }
    }
}
