use glam::{DMat2, DVec2};

/// Where a preview lies, counted from where it lay at first: mirrored left to right at the vertical line through
/// `about`, then turned around `about`, then moved by `shift`. Lengths are millimetres.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Pose {
    pub shift: [f64; 2],
    /// Counterclockwise.
    pub degrees: f64,
    pub is_mirrored: bool,
    pub about: [f64; 2],
}

impl Pose {
    /// Whether these are numbers that the graphics device can express.
    pub(crate) fn is_sound(&self) -> bool {
        let ([dx, dy], [x, y]) = (self.shift, self.about);
        [dx, dy, self.degrees, x, y].iter().all(|number| (*number as f32).is_finite())
    }

    /// Where the unit vectors along x and y point after mirroring and turning.
    pub(crate) fn turn(&self) -> DMat2 {
        let x = if self.is_mirrored { -1.0 } else { 1.0 };
        DMat2::from_angle((self.degrees % 360.0).to_radians()) * DMat2::from_diagonal(DVec2::new(x, 1.0))
    }

    /// The place that the pose brings to `place`.
    pub(crate) fn before(&self, place: DVec2) -> DVec2 {
        let [shift, about] = [self.shift, self.about].map(DVec2::from_array);
        self.turn().transpose() * (place - shift - about) + about
    }
}
