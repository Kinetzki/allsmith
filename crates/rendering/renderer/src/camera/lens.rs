use glam::{DMat4, DVec2, DVec3, DVec4};

use super::{Camera, FIELD_OF_VIEW, Size};
use crate::{
    Projection,
    spatial::{Plane, Sight},
};

/// How far edge lines are drawn in front of where they are, in CSS pixels. Keeps rounding from breaking up a
/// line on a surface, and is little enough for a thin wall to hide the lines behind it.
const LINE_LIFT: f64 = 0.25;

/// A camera at one moment, looking at one scene.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Lens {
    pub view: DMat4,
    /// Depth runs from 1 at the near plane to 0 at the far plane, which keeps distant surfaces apart.
    pub projection: DMat4,
    pub size: Size,
    pub near: f64,
    pub far: f64,
    pub is_perspective: bool,
    /// Where the view is cut open.
    pub section: Option<Plane>,
    eye: DVec3,
    /// Camera axes: right, up, forward.
    axes: [DVec3; 3],
    /// World size of a CSS pixel at depth 1 in perspective, or at any depth otherwise.
    pixel: f64,
}

impl Camera {
    /// `corners` surround the scene.
    pub fn lens(&self, corners: impl Iterator<Item = DVec3>, size: Size) -> Lens {
        let (near, far) = self.depth_range(corners);
        let eye = self.target - self.forward() * self.distance();
        let is_perspective = self.projection == Projection::Perspective;
        let slope = (FIELD_OF_VIEW / 2.0).tan();
        let pixel = if is_perspective { 2.0 * slope / size.height } else { self.height / size.height };
        let (x, y) = (2.0 / (pixel * size.width), 2.0 / (pixel * size.height));
        let projection = if is_perspective {
            DMat4::from_cols(
                DVec4::new(x, 0.0, 0.0, 0.0),
                DVec4::new(0.0, y, 0.0, 0.0),
                DVec4::new(0.0, 0.0, near / (far - near), -1.0),
                DVec4::new(0.0, 0.0, near * far / (far - near), 0.0),
            )
        } else {
            DMat4::from_cols(
                DVec4::new(x, 0.0, 0.0, 0.0),
                DVec4::new(0.0, y, 0.0, 0.0),
                DVec4::new(0.0, 0.0, 1.0 / (far - near), 0.0),
                DVec4::new(0.0, 0.0, far / (far - near), 1.0),
            )
        };
        Lens {
            view: DMat4::from_rotation_translation(self.rotation, eye).inverse(),
            projection,
            size,
            near,
            far,
            is_perspective,
            section: None,
            eye,
            axes: [self.right(), self.up(), self.forward()],
            pixel,
        }
    }

    /// How far behind the target a point at this lens depth lies.
    pub fn depth_behind_target(&self, depth: f64) -> f64 {
        depth - self.distance()
    }
}

impl Lens {
    pub fn view_projection(&self) -> DMat4 {
        self.projection * self.view
    }

    /// The size of a CSS pixel at a depth, in millimetres.
    pub fn pixel_at(&self, depth: f64) -> f64 {
        if self.is_perspective { self.pixel * depth } else { self.pixel }
    }

    pub fn sight(&self, at: DVec2) -> Sight {
        let [right, up, forward] = self.axes;
        let offset = (right * (at.x - self.size.width / 2.0) + up * (self.size.height / 2.0 - at.y)) * self.pixel;
        let (origin, direction) =
            if self.is_perspective { (self.eye, forward + offset) } else { (self.eye + offset, forward) };
        Sight { origin, direction, near: self.near, far: self.far }
    }

    /// Where a point given by its view coordinates appears, in CSS pixels.
    pub fn screen(&self, view_point: DVec3) -> DVec2 {
        let pixel = self.pixel_at(-view_point.z);
        DVec2::new(self.size.width / 2.0 + view_point.x / pixel, self.size.height / 2.0 - view_point.y / pixel)
    }

    /// Moves lines toward the viewer: a distance, or in perspective a share of the depth.
    pub fn line_lift(&self) -> f64 {
        self.pixel * LINE_LIFT
    }

    /// Whether a line at this depth is drawn behind a surface.
    pub fn hides(&self, surface_depth: f64, line_depth: f64) -> bool {
        surface_depth < line_depth - LINE_LIFT * self.pixel_at(line_depth)
    }
}
