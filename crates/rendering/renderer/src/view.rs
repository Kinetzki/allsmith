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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Projection {
    #[default]
    Orthographic,
    Perspective,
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
