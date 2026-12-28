//! The direction in which most parts leave.

use std::cmp::Ordering;

use allsmith_doc_model::Point3;
use glam::DVec3;

use crate::{Part, tree::Joint};

/// The cosine of 1°. Axes with less than that between them count as the same (A462).
const SAME: f64 = 0.99985;

/// The axis along which the largest parts are joined (A462), or Z when no joint has one. The parts are those seen along Z.
pub fn main_direction(parts: &[Part<'_>], joints: &[Joint]) -> DVec3 {
    let volume = |joint: &Joint| parts[joint.child].seen.bounds.volume();
    let mut joined: Vec<(f64, DVec3)> = joints.iter().filter_map(|joint| Some((volume(joint), joint.axis?))).collect();
    // The order of the list decides nothing.
    joined.sort_by(|(a, one), (b, other)| b.total_cmp(a).then_with(|| by_height(other, one)));
    let mut axes: Vec<(f64, DVec3)> = Vec::new();
    for (volume, axis) in joined {
        match axes.iter_mut().find(|(_, known)| is_same(*known, axis)) {
            Some((sum, _)) => *sum += volume,
            None => axes.push((volume, axis)),
        }
    }
    axes.into_iter().reduce(|best, next| if next.0 > best.0 { next } else { best }).map_or(DVec3::Z, |(_, axis)| axis)
}

pub fn is_same(axis: DVec3, other: DVec3) -> bool {
    axis.dot(other).abs() > SAME
}

/// Both ends of an axis mean the same, so this takes the one that points upwards most. `None` when it has no length.
pub fn upwards(axis: Point3) -> Option<DVec3> {
    let axis = DVec3::from_array(axis).try_normalize()?;
    let main = (0..3).max_by(|a, b| axis[*a].abs().total_cmp(&axis[*b].abs()))?;
    Some(axis * axis[main].signum())
}

/// First by Z, then by Y and X.
pub fn by_height(a: &DVec3, b: &DVec3) -> Ordering {
    a.z.total_cmp(&b.z).then(a.y.total_cmp(&b.y)).then(a.x.total_cmp(&b.x))
}
