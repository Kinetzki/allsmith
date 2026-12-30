/// Named directions the viewer looks from. Z is up and Front looks along +Y.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StandardView {
    Front,
    Back,
    Left,
    Right,
    Top,
    Bottom,
    Isometric,
}

impl StandardView {
    /// Which way the viewer looks. The length has no meaning.
    pub(crate) fn direction(self) -> [f32; 3] {
        match self {
            Self::Front => [0.0, 1.0, 0.0],
            Self::Back => [0.0, -1.0, 0.0],
            Self::Left => [1.0, 0.0, 0.0],
            Self::Right => [-1.0, 0.0, 0.0],
            Self::Top => [0.0, 0.0, -1.0],
            Self::Bottom => [0.0, 0.0, 1.0],
            Self::Isometric => [-1.0, 1.0, -1.0],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Projection {
    #[default]
    Orthographic,
    Perspective,
}

/// A plane that cuts a view open. What lies on the side that it faces is not shown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Section {
    /// Of any length but 0.
    pub normal: [f32; 3],
    /// From the origin along the normal, in millimetres.
    pub distance: f32,
}

/// Millimetres in model space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ViewSpec {
    /// Fits the whole scene in the image.
    Fit {
        from: StandardView,
        projection: Projection,
    },
    Look {
        eye: [f32; 3],
        target: [f32; 3],
        up: [f32; 3],
        projection: Projection,
    },
}

impl ViewSpec {
    /// Which way the viewer looks. The length has no meaning.
    pub fn direction(&self) -> [f32; 3] {
        match self {
            Self::Fit { from, .. } => from.direction(),
            Self::Look { eye, target, .. } => [0, 1, 2].map(|axis| target[axis] - eye[axis]),
        }
    }
}
