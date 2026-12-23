use glam::DVec3;

use super::{circle, target::Located};

/// Points on the border of a flat face, or its centre when the border is unknown.
pub fn outline(located: &Located<'_>, centre: DVec3) -> Vec<DVec3> {
    let mut points = Vec::new();
    for edge in located.face_edges() {
        match circle::of_edge(edge, &located.placed) {
            Ok(circle) => points.extend(circle.samples()),
            Err(_) => points.extend([located.placed.point(edge.start), located.placed.point(edge.end)]),
        }
    }
    if points.is_empty() { vec![centre] } else { points }
}
