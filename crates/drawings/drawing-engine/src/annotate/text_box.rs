use glam::{DVec2, dvec2};

/// Average advance of a character in proportion to the height of a capital. Viewers draw the
/// text in different fonts, so this errs on the wide side.
const CHARACTER_WIDTH: f64 = 0.8;
const MARGIN: f64 = 1.0;

/// The space kept free for a text, which is always horizontal.
pub struct TextBox {
    pub centre: DVec2,
    half: DVec2,
}

impl TextBox {
    /// `height` is that of a capital.
    pub fn around(centre: DVec2, text: &str, height: f64) -> Self {
        let width = text.chars().count() as f64 * CHARACTER_WIDTH * height;
        Self { centre, half: dvec2(width, height) / 2.0 + MARGIN }
    }

    /// Distance from the centre to the border along a unit direction.
    pub fn reach(&self, direction: DVec2) -> f64 {
        let to_border = self.half / direction.abs();
        to_border.min_element()
    }
}
