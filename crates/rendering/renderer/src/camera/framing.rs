use glam::DVec3;

use super::{Camera, FIELD_OF_VIEW, Size};
use crate::{Projection, spatial::Bounds};

/// The part of the picture that a fitted scene fills.
const FILL: f64 = 0.86;

impl Camera {
    /// Moves so that all corners are visible, without turning. Does nothing for an empty scene.
    pub fn fit(&mut self, corners: &[DVec3], size: Size) {
        if corners.is_empty() {
            return;
        }
        let to_view = self.rotation.inverse();
        let points: Vec<DVec3> = corners.iter().map(|corner| to_view * *corner).collect();
        let extent = Bounds::around(points.iter().copied());
        let middle = (extent.min + extent.max) / 2.0;
        let half = (extent.max - extent.min) / 2.0;
        let aspect = size.width / size.height;
        let (target, half_height) = match self.projection {
            Projection::Orthographic => (middle, half.y.max(half.x / aspect) / FILL),
            Projection::Perspective => {
                let slope = (FIELD_OF_VIEW / 2.0).tan();
                let (x, eye_for_width) = tightest_eye(&points, DVec3::X, slope * aspect * FILL);
                let (y, eye_for_height) = tightest_eye(&points, DVec3::Y, slope * FILL);
                let eye = eye_for_width.max(eye_for_height).max(extent.max.z + half.z * 0.1);
                (DVec3::new(x, y, middle.z), (eye - middle.z) * slope)
            }
        };
        self.target = self.rotation * target;
        self.height = 2.0 * if half_height > 0.0 { half_height } else { 1.0 };
    }

    /// Depths that enclose the scene, measured from the eye, with room for lines drawn in front of it.
    pub(super) fn depth_range(&self, corners: impl Iterator<Item = DVec3>) -> (f64, f64) {
        let distance = self.distance();
        let middle = self.forward().dot(self.target) - distance;
        let (nearest, farthest) = corners
            .map(|corner| self.forward().dot(corner) - middle)
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), depth| (low.min(depth), high.max(depth)));
        let (nearest, farthest) = if nearest <= farthest { (nearest, farthest) } else { (distance, distance) };
        let margin = (farthest - nearest) * 0.05 + self.height * 0.05;
        match self.projection {
            Projection::Orthographic => (nearest - margin, farthest + margin),
            Projection::Perspective => {
                let near = (nearest - margin).max(distance * 0.02);
                (near, (farthest + margin).max(near * 2.0))
            }
        }
    }
}

/// The closest eye that sees all points between two planes which open by `slope` to either side:
/// its position along `axis`, midway between them, and along Z.
fn tightest_eye(points: &[DVec3], axis: DVec3, slope: f64) -> (f64, f64) {
    let farthest = |direction: DVec3| points.iter().map(|point| point.dot(direction)).fold(f64::NEG_INFINITY, f64::max);
    let positive = farthest(axis + DVec3::Z * slope);
    let negative = farthest(-axis + DVec3::Z * slope);
    ((positive - negative) / 2.0, (positive + negative) / (2.0 * slope))
}
