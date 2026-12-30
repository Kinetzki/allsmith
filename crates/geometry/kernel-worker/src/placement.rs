//! Rigid placements and mirror images as the 3x4 row matrices the bridge takes.

use allsmith_doc_model::{Point3, Transform};
use allsmith_occt_bridge::Frame;
use glam::{DAffine3, DMat3, DQuat, DVec3};

pub type Matrix = [f64; 12];

pub fn rows(transform: &DAffine3) -> Matrix {
    let (m, t) = (transform.matrix3, transform.translation);
    [
        m.x_axis.x, m.y_axis.x, m.z_axis.x, t.x, //
        m.x_axis.y, m.y_axis.y, m.z_axis.y, t.y, //
        m.x_axis.z, m.y_axis.z, m.z_axis.z, t.z,
    ]
}

/// `None` when the numbers are no rigid placement.
pub fn rigid(transform: &Transform) -> Option<DAffine3> {
    let rotation = DQuat::from_array(transform.rotation);
    let translation = DVec3::from_array(transform.translation);
    let is_usable = rotation.is_finite() && translation.is_finite() && (rotation.length() - 1.0).abs() < 1e-3;
    is_usable.then(|| DAffine3::from_rotation_translation(rotation.normalize(), translation))
}

pub fn rotation(origin: Point3, axis: Point3, degrees: f64) -> DAffine3 {
    let origin = DVec3::from_array(origin);
    let turn = DAffine3::from_axis_angle(DVec3::from_array(axis).normalize(), degrees.to_radians());
    DAffine3::from_translation(origin) * turn * DAffine3::from_translation(-origin)
}

pub fn mirror(plane: &Frame) -> DAffine3 {
    let (origin, normal) = (DVec3::from_array(plane.origin), DVec3::from_array(plane.normal).normalize());
    let flip = DMat3::from_cols(DVec3::X, DVec3::Y, DVec3::Z)
        - 2.0 * DMat3::from_cols(normal * normal.x, normal * normal.y, normal * normal.z);
    DAffine3::from_mat3_translation(flip, 2.0 * normal.dot(origin) * normal)
}

/// The point of a frame at the sketch coordinates `at`.
pub fn on_plane(frame: &Frame, at: [f64; 2]) -> DVec3 {
    let x = DVec3::from_array(frame.x_direction);
    let y = DVec3::from_array(frame.normal).cross(x);
    DVec3::from_array(frame.origin) + x * at[0] + y * at[1]
}

/// The sketch coordinates of the place on a frame's plane that is nearest to the point.
pub fn in_plane(frame: &Frame, point: Point3) -> [f64; 2] {
    let x = DVec3::from_array(frame.x_direction);
    let y = DVec3::from_array(frame.normal).cross(x);
    let from_origin = DVec3::from_array(point) - DVec3::from_array(frame.origin);
    [from_origin.dot(x), from_origin.dot(y)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_apply_rotation_then_translation() {
        let quarter_turn =
            Transform { translation: [10.0, 0.0, 0.0], rotation: [0.0, 0.0, 0.5_f64.sqrt(), 0.5_f64.sqrt()] };
        let m = rows(&rigid(&quarter_turn).unwrap());
        let x = 1.0;
        // X turns into Y, then moves by 10 along X.
        let moved = [m[0] * x + m[3], m[4] * x + m[7], m[8] * x + m[11]];
        assert!(DVec3::from_array(moved).distance(DVec3::new(10.0, 1.0, 0.0)) < 1e-12);
    }

    #[test]
    fn broken_placements_are_refused() {
        for rotation in [[0.0; 4], [f64::NAN, 0.0, 0.0, 1.0], [1.0, 1.0, 1.0, 1.0]] {
            assert_eq!(rigid(&Transform { translation: [0.0; 3], rotation }), None);
        }
        let far = Transform { translation: [f64::INFINITY, 0.0, 0.0], ..Transform::IDENTITY };
        assert_eq!(rigid(&far), None);
    }

    #[test]
    fn a_point_beside_the_plane_is_seen_from_straight_above() {
        let frame = Frame { origin: [5.0, 1.0, 2.0], x_direction: [0.0, 1.0, 0.0], normal: [1.0, 0.0, 0.0] };
        let above = on_plane(&frame, [3.0, -4.0]) + DVec3::X * 7.0;
        assert_eq!(in_plane(&frame, above.to_array()), [3.0, -4.0]);
    }

    #[test]
    fn mirroring_flips_the_side_of_the_plane() {
        let plane = Frame { origin: [5.0, 0.0, 0.0], x_direction: [0.0, 1.0, 0.0], normal: [1.0, 0.0, 0.0] };
        let image = mirror(&plane).transform_point3(DVec3::new(2.0, 3.0, 4.0));
        assert!(image.distance(DVec3::new(8.0, 3.0, 4.0)) < 1e-12);
    }
}
