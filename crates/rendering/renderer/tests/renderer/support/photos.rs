//! Pictures of flat views and what is expected in them.

use std::sync::{Arc, OnceLock};

use allsmith_flat_scene::{Color, Pen, Piece};
use allsmith_renderer::{FlatViewport, OffscreenRenderer};

use super::{Picture, rectangle};

/// What `scenes` have behind them.
pub const BACKGROUND: Color = [0, 16, 35, 255];
pub const RED: Color = [200, 52, 52, 255];
pub const GREEN: Color = [127, 200, 127, 255];
pub const YELLOW: Color = [242, 237, 161, 255];

pub fn renderer() -> &'static OffscreenRenderer {
    static RENDERER: OnceLock<OffscreenRenderer> = OnceLock::new();
    RENDERER.get_or_init(|| OffscreenRenderer::new().expect("a hardware or software adapter exists"))
}

pub fn photograph(viewport: &FlatViewport) -> Picture {
    Picture::decode(&renderer().render_flat_viewport(viewport).expect("the viewport renders"))
}

/// A rectangle in a piece and an item of the same name.
pub fn surface(name: &str, color: Color, min: [f64; 2], max: [f64; 2]) -> Arc<Piece> {
    let mut pen = Pen::new(name, color);
    rectangle(pen.item(name), min, max);
    pen.finish().unwrap()
}

/// Rounding may differ by one step between graphics devices, and once more for every layer.
#[track_caller]
pub fn assert_color(picture: &Picture, (x, y): (u32, u32), expected: Color) {
    let actual = picture.at(x, y);
    let is_equal = actual.iter().zip(expected).all(|(a, b)| a.abs_diff(b) <= 2);
    assert!(is_equal, "{actual:?} instead of {expected:?} at ({x}, {y})");
}

/// What a translucent colour looks like on an opaque one.
pub fn over(upper: Color, lower: Color) -> Color {
    let opacity = f64::from(upper[3]) / 255.0;
    let mix = |upper: u8, lower: u8| (opacity * f64::from(upper) + (1.0 - opacity) * f64::from(lower)).round() as u8;
    [mix(upper[0], lower[0]), mix(upper[1], lower[1]), mix(upper[2], lower[2]), 255]
}

/// The pixel whose lower left corner lies this many pixels to the right of the middle and above it.
pub fn pixel(x: i32, y: i32) -> (u32, u32) {
    ((200 + x) as u32, (199 - y) as u32)
}

/// Checks that a rectangle is filled up to its corners, and not beyond. In pixels from the middle.
#[track_caller]
pub fn assert_fills(picture: &Picture, color: Color, [[left, bottom], [right, top]]: [[i32; 2]; 2]) {
    for (x, beside) in [(left, left - 1), (right - 1, right)] {
        for (y, outside) in [(bottom, bottom - 1), (top - 1, top)] {
            assert_color(picture, pixel(x, y), color);
            for (x, y) in [(beside, y), (x, outside)] {
                let (column, row) = pixel(x, y);
                assert_ne!(picture.at(column, row), color, "at ({column}, {row}), which is outside");
            }
        }
    }
}
