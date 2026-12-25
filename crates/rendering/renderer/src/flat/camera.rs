use allsmith_flat_scene::View;
use glam::DVec2;

use crate::camera::Size;

/// The part of the picture that a fitted view fills.
const FILL: f64 = 0.95;

/// Nothing is shown larger than this, in millimetres per CSS pixel.
const CLOSEST: f64 = 1e-3;

/// How many times smaller than fitted a view can be made.
const MAX_SHRINK: f64 = 20.0;

/// The part of a flat scene that is shown. It does not depend on the size of the picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct FlatCamera {
    /// The place in the middle of the picture, in millimetres.
    pub center: DVec2,
    /// Millimetres per CSS pixel.
    pub pixel: f64,
}

/// A place that is to be in the middle of the picture.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Spot {
    pub place: DVec2,
    /// How much around it has to be visible, in millimetres.
    pub radius: f64,
    /// Whether to come nearer, too, until not much more than that is visible.
    pub is_close: bool,
}

impl Default for FlatCamera {
    fn default() -> Self {
        Self { center: DVec2::ZERO, pixel: 1.0 }
    }
}

impl FlatCamera {
    /// Shows the whole view with a small margin.
    pub fn fitted(view: &View, size: Size) -> Self {
        let [min, max] = [view.min, view.max].map(DVec2::from_array);
        Self { center: min.midpoint(max), pixel: pixel_around(max - min, size) }
    }

    /// The place in the scene at a point of the picture.
    pub fn place(&self, at: DVec2, size: Size) -> DVec2 {
        let from_middle = DVec2::new(at.x - size.width / 2.0, size.height / 2.0 - at.y);
        self.center + from_middle * self.pixel
    }

    /// Moves the scene along with the pointer.
    pub fn pan(&mut self, dx: f64, dy: f64) {
        self.move_to(self.center + DVec2::new(-dx, dy) * self.pixel);
    }

    /// Enlarges the picture `factor` times, as far as that makes sense for `view`, and keeps the place under `at`.
    pub fn zoom(&mut self, factor: f64, at: DVec2, view: &View, size: Size) {
        // A scene that has become smaller must not make the picture jump.
        let farthest = (Self::fitted(view, size).pixel * MAX_SHRINK).max(self.pixel);
        let pixel = (self.pixel / factor).clamp(CLOSEST, farthest);
        let place = self.place(at, size);
        self.move_to(place + (self.center - place) * (pixel / self.pixel));
        self.pixel = pixel;
    }

    pub fn show(&mut self, spot: Spot, size: Size) {
        self.move_to(spot.place);
        let pixel = pixel_around(DVec2::splat(2.0 * spot.radius), size);
        self.pixel = if spot.is_close { pixel } else { self.pixel.max(pixel) };
    }

    /// Stays where it is when the graphics device could not express the new place.
    fn move_to(&mut self, center: DVec2) {
        if center.as_vec2().is_finite() {
            self.center = center;
        }
    }
}

/// The scale at which something of this extent fits into the picture.
fn pixel_around(extent: DVec2, size: Size) -> f64 {
    ((extent / DVec2::new(size.width, size.height)).max_element() / FILL).max(CLOSEST)
}
