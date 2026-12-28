mod framing;
mod lens;
mod navigation;

pub(crate) use lens::Lens;

use glam::{DQuat, DVec3};

use crate::{Projection, RenderError, StandardView, ViewSpec};

/// Vertical field of view of the perspective projection, in radians.
const FIELD_OF_VIEW: f64 = 0.6;

/// Where the viewer stands. Looks along its own -Z with +Y up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Camera {
    /// The point in the middle of the picture that the camera turns around.
    target: DVec3,
    rotation: DQuat,
    /// Millimetres from the bottom to the top of the picture at the target.
    height: f64,
    projection: Projection,
}

/// Picture size in CSS pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Size {
    pub width: f64,
    pub height: f64,
}

impl Size {
    /// Width and height in device pixels, never nothing.
    pub fn in_pixels(self, pixel_ratio: f64) -> (u32, u32) {
        let pixels = |css: f64| (css * pixel_ratio).round().max(1.0) as u32;
        (pixels(self.width), pixels(self.height))
    }
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            target: DVec3::ZERO,
            rotation: rotation_from(StandardView::Isometric),
            height: 200.0,
            projection: Projection::default(),
        }
    }
}

impl Camera {
    /// `corners` surround the scene.
    pub fn from_spec(spec: &ViewSpec, corners: &[DVec3], size: Size) -> Result<Self, RenderError> {
        match *spec {
            ViewSpec::Fit { from, projection } => {
                let mut camera = Self { rotation: rotation_from(from), projection, ..Self::default() };
                camera.fit(corners, size);
                Ok(camera)
            }
            ViewSpec::Look { eye, target, up, projection } => {
                let [eye, target, up] = [eye, target, up].map(|v| DVec3::from_array(v.map(f64::from)));
                let no_direction = || RenderError::Failed("the view has no direction".to_owned());
                let rotation = facing(target - eye, up).ok_or_else(no_direction)?;
                let height = eye.distance(target) * 2.0 * (FIELD_OF_VIEW / 2.0).tan();
                Ok(Self { target, rotation, height, projection })
            }
        }
    }

    pub fn to_numbers(self) -> [f64; 9] {
        let ([x, y, z], [i, j, k, w]) = (self.target.to_array(), self.rotation.to_array());
        [x, y, z, i, j, k, w, self.height, number_of(self.projection)]
    }

    /// Nothing for numbers that `to_numbers` cannot have given out.
    pub fn from_numbers(numbers: &[f64]) -> Option<Self> {
        let &[x, y, z, i, j, k, w, height, projection] = numbers else { return None };
        let (target, rotation) = (DVec3::new(x, y, z), DQuat::from_xyzw(i, j, k, w));
        let projection = PROJECTIONS.into_iter().find(|kind| number_of(*kind) == projection)?;
        let is_camera = target.is_finite() && rotation.is_normalized() && height.is_finite() && height > 0.0;
        is_camera.then_some(Self { target, rotation, height, projection })
    }

    pub fn set_projection(&mut self, projection: Projection) {
        self.projection = projection;
    }

    fn right(&self) -> DVec3 {
        self.rotation * DVec3::X
    }

    fn up(&self) -> DVec3 {
        self.rotation * DVec3::Y
    }

    fn forward(&self) -> DVec3 {
        self.rotation * DVec3::NEG_Z
    }

    /// From the eye to the target. Also used for the orthographic eye, whose depth has no effect.
    fn distance(&self) -> f64 {
        self.height / (2.0 * (FIELD_OF_VIEW / 2.0).tan())
    }
}

const PROJECTIONS: [Projection; 2] = [Projection::Orthographic, Projection::Perspective];

fn number_of(projection: Projection) -> f64 {
    match projection {
        Projection::Orthographic => 0.0,
        Projection::Perspective => 1.0,
    }
}

/// The rotation that looks along `forward`. A useless `up` is replaced; a useless `forward` gives nothing.
fn facing(forward: DVec3, up: DVec3) -> Option<DQuat> {
    let forward = forward.try_normalize()?;
    let right = [up, DVec3::Z, DVec3::Y].into_iter().find_map(|up| {
        let right = forward.cross(up.try_normalize()?);
        (right.length() > 1e-6).then(|| right.normalize())
    })?;
    Some(DQuat::from_rotation_axes(right, right.cross(forward), -forward))
}

fn rotation_from(view: StandardView) -> DQuat {
    let (forward, up) = match view {
        StandardView::Front => (DVec3::Y, DVec3::Z),
        StandardView::Back => (DVec3::NEG_Y, DVec3::Z),
        StandardView::Left => (DVec3::X, DVec3::Z),
        StandardView::Right => (DVec3::NEG_X, DVec3::Z),
        StandardView::Top => (DVec3::NEG_Z, DVec3::Y),
        StandardView::Bottom => (DVec3::Z, DVec3::NEG_Y),
        StandardView::Isometric => (DVec3::new(-1.0, 1.0, -1.0), DVec3::Z),
    };
    facing(forward, up).unwrap_or_default()
}
