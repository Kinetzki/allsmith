use std::f64::consts::FRAC_PI_2;

use glam::{DQuat, DVec3};

use super::{Camera, Size, facing, rotation_from};
use crate::{Projection, StandardView};

const RADIANS_PER_PIXEL: f64 = 0.008;
const HEIGHT_RANGE: std::ops::RangeInclusive<f64> = 1e-3..=1e8;

impl Camera {
    pub fn look_from(&mut self, view: StandardView) {
        self.rotation = rotation_from(view);
    }

    /// Faces the front of a plane with its origin in the middle. Ignores a plane without a direction.
    pub fn look_at_plane(&mut self, origin: DVec3, normal: DVec3, up: DVec3) {
        if let Some(rotation) = facing(-normal, up).filter(|_| origin.is_finite()) {
            self.target = origin;
            self.rotation = rotation;
        }
    }

    /// Turns like a turntable: the model follows the cursor and Z stays upright.
    pub fn orbit(&mut self, dx: f64, dy: f64) {
        let turn = DQuat::from_rotation_z(-dx * RADIANS_PER_PIXEL);
        let tilt = DQuat::from_axis_angle(self.right(), -self.allowed_tilt(dy * RADIANS_PER_PIXEL));
        self.rotation = (turn * tilt * self.rotation).normalize();
    }

    /// Stops at the poles, unless the view is already rolled and has no upright to keep.
    fn allowed_tilt(&self, tilt: f64) -> f64 {
        const TOLERANCE: f64 = 1e-6;
        if self.right().z.abs() > TOLERANCE || self.up().z < -TOLERANCE {
            return tilt;
        }
        let elevation = (-self.forward().z).clamp(-1.0, 1.0).asin();
        (elevation + tilt).clamp(-FRAC_PI_2, FRAC_PI_2) - elevation
    }

    pub fn pan(&mut self, dx: f64, dy: f64, size: Size) {
        let pixel = self.height / size.height;
        self.target += (self.up() * dy - self.right() * dx) * pixel;
    }

    /// Enlarges the picture `factor` times around the point seen at (x, y). `depth` is how far that
    /// point lies behind the target; the camera then turns around that depth.
    pub fn zoom(&mut self, factor: f64, x: f64, y: f64, depth: f64, size: Size) {
        let pixel = self.height / size.height;
        let offset = self.right() * ((x - size.width / 2.0) * pixel) + self.up() * ((size.height / 2.0 - y) * pixel);
        let distance = self.distance();
        let reach = match self.projection {
            Projection::Orthographic => 1.0,
            Projection::Perspective => (distance + depth) / distance,
        };
        let height = (self.height * reach / factor).clamp(*HEIGHT_RANGE.start(), *HEIGHT_RANGE.end());
        let shrink = height / (self.height * reach);
        self.target += offset * (reach * (1.0 - shrink)) + self.forward() * depth;
        self.height = height;
    }
}
