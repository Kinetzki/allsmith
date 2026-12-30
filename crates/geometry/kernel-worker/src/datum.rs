//! Finds the planes and axes that features are placed on.

use allsmith_doc_model::{AxisRef, BasePlane, PlaneRef, Point3, ShapeRef};
use allsmith_kernel_proto::{CurveKind, SurfaceKind};
use allsmith_occt_bridge::Frame;
use glam::DVec3;

use crate::{
    error::{Result, rejected},
    placement::{on_plane, rotation},
    state::PartState,
};

/// The sine of 0.01 degrees. Directions that differ by less count as parallel.
pub const PARALLEL: f64 = 1.745e-4;

/// X runs along the first letter of a principal plane and Y along the second, so XZ faces -Y.
const XY: Frame = Frame { origin: [0.0; 3], x_direction: [1.0, 0.0, 0.0], normal: [0.0, 0.0, 1.0] };
const XZ: Frame = Frame { origin: [0.0; 3], x_direction: [1.0, 0.0, 0.0], normal: [0.0, -1.0, 0.0] };
const YZ: Frame = Frame { origin: [0.0; 3], x_direction: [0.0, 1.0, 0.0], normal: [1.0, 0.0, 0.0] };

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Axis {
    pub origin: Point3,
    pub direction: Point3,
}

/// The sketch frame of a plane.
pub fn plane(state: &PartState, plane: &PlaneRef) -> Result<Frame> {
    let on = |face| flat_face(state, face, "a plane needs a flat face");
    let (frame, offset) = match plane {
        PlaneRef::Xy { offset } => (XY, offset),
        PlaneRef::Xz { offset } => (XZ, offset),
        PlaneRef::Yz { offset } => (YZ, offset),
        PlaneRef::Face { face, offset } => (on(face)?, offset),
        PlaneRef::Middle { first, second, offset } => (midway(&on(first)?, &on(second)?)?, offset),
        PlaneRef::Turned { from, around, angle, offset } => {
            let from = match from {
                BasePlane::Xy {} => XY,
                BasePlane::Xz {} => XZ,
                BasePlane::Yz {} => YZ,
                BasePlane::Face { face } => on(face)?,
            };
            (turned(&from, axis(state, around)?, *angle)?, offset)
        }
    };
    if !offset.is_finite() {
        return Err(rejected("the plane's offset is not a number"));
    }
    Ok(moved(&frame, *offset))
}

/// The frame of a flat face, which looks out of its body. A curved one is refused for this reason.
pub fn flat_face(state: &PartState, face: &ShapeRef, reason: &str) -> Result<Frame> {
    let found = state.find(face)?;
    let info = &state.topology()?.bodies[found.body].faces[found.shape];
    if info.surface != SurfaceKind::Plane {
        return Err(rejected(reason));
    }
    Ok(Frame { origin: info.origin, x_direction: info.x_direction, normal: info.direction })
}

/// The same plane, moved along its normal.
pub fn moved(frame: &Frame, by: f64) -> Frame {
    let origin = DVec3::from_array(frame.origin) + DVec3::from_array(frame.normal) * by;
    Frame { origin: origin.to_array(), ..*frame }
}

/// How far the plane has to move along its normal to go through the point.
fn way_to(frame: &Frame, point: Point3) -> f64 {
    (DVec3::from_array(point) - DVec3::from_array(frame.origin)).dot(DVec3::from_array(frame.normal))
}

fn midway(first: &Frame, second: &Frame) -> Result<Frame> {
    let across = DVec3::from_array(first.normal).cross(DVec3::from_array(second.normal));
    if across.length() > PARALLEL {
        return Err(rejected("the two faces are not parallel, so no plane lies midway between them"));
    }
    Ok(moved(first, way_to(first, second.origin) / 2.0))
}

/// The axis stays in the plane that it lies along, so what is drawn there turns like a door. A plane that the axis
/// crosses turns around that point.
fn turned(from: &Frame, axis: Axis, degrees: f64) -> Result<Frame> {
    if !degrees.is_finite() {
        return Err(rejected("the plane's angle is not a number"));
    }
    let is_along = DVec3::from_array(from.normal).dot(DVec3::from_array(axis.direction)).abs() < PARALLEL;
    let from = if is_along { moved(from, way_to(from, axis.origin)) } else { *from };
    let turn = rotation(axis.origin, axis.direction, degrees);
    let direction = |direction: Point3| turn.transform_vector3(DVec3::from_array(direction)).to_array();
    Ok(Frame {
        origin: turn.transform_point3(DVec3::from_array(from.origin)).to_array(),
        x_direction: direction(from.x_direction),
        normal: direction(from.normal),
    })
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
