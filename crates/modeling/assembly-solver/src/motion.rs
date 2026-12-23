//! What a joint's values do to the child's frame, seen from the parent's.

use allsmith_doc_model::{Joint, JointMotion};
use glam::{DQuat, DVec3};

use crate::pose::Pose;

/// `child` is the frame on the child, in the part's own coordinates.
pub(crate) fn motion(joint: &Joint, child: Pose) -> Pose {
    let (degrees, translation) = match joint.motion {
        JointMotion::Rigid => (0.0, DVec3::ZERO),
        JointMotion::Revolute { angle } => (angle, DVec3::ZERO),
        JointMotion::Slider { distance } => (0.0, DVec3::Z * distance),
        JointMotion::Cylindrical { angle, distance } => (angle, DVec3::Z * distance),
        JointMotion::Planar { x, y, angle } => (angle, DVec3::new(x, y, 0.0)),
    };
    // Whole turns first, so that a large angle loses no precision.
    let moved = Pose { rotation: DQuat::from_rotation_z((degrees % 360.0).to_radians()), translation };
    if joint.flip { moved * turned_over(child) } else { moved }
}

/// Half a turn that points Z the other way.
///
/// Two faces that look at each other must meet without turning their parts. Their frames differ
/// in Z and one more axis: that is Y for faces looking straight up or down, where the worker
/// gives both the same X, and X for all others, where Y points up on both.
fn turned_over(child: Pose) -> Pose {
    /// The worker takes directions closer to vertical than this for vertical.
    const ALIGNED: f64 = 1e-9;
    let looks_up_or_down = (child.rotation * DVec3::Y).z.abs() <= ALIGNED;
    let axis = if looks_up_or_down { DVec3::X } else { DVec3::Y };
    Pose { rotation: DQuat::from_xyzw(axis.x, axis.y, axis.z, 0.0), translation: DVec3::ZERO }
}
