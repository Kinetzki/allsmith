//! Every colour and line width of the viewport. Colours are sRGB with alpha.

pub(crate) type Color = [f32; 4];

pub(crate) struct LineStyle {
    pub color: Color,
    /// CSS pixels.
    pub width: f32,
    /// Lines with more lift are drawn over lines with less.
    pub lift: f32,
}

pub(crate) const BACKGROUND_TOP: Color = srgb(0xEE, 0xF1, 0xF5, 1.0);
pub(crate) const BACKGROUND_BOTTOM: Color = srgb(0xCB, 0xD3, 0xDC, 1.0);

pub(crate) const EDGE: LineStyle = LineStyle { color: srgb(0x1F, 0x24, 0x2B, 1.0), width: 1.5, lift: 1.0 };

pub(crate) const HOVER_FACE: Color = srgb(0xFF, 0xB0, 0x2E, 0.45);
pub(crate) const HOVER_EDGE: LineStyle = LineStyle { color: srgb(0xF0, 0x8C, 0x00, 1.0), width: 3.5, lift: 4.0 };
pub(crate) const SELECTED_FACE: Color = srgb(0x1C, 0x7E, 0xF2, 0.6);
pub(crate) const SELECTED_EDGE: LineStyle = LineStyle { color: srgb(0x0B, 0x5F, 0xD0, 1.0), width: 3.5, lift: 4.0 };

pub(crate) const AXIS_X: Color = srgb(0xD9, 0x3A, 0x3A, 1.0);
pub(crate) const AXIS_Y: Color = srgb(0x2F, 0x9E, 0x44, 1.0);
pub(crate) const AXIS_Z: Color = srgb(0x2B, 0x6C, 0xD4, 1.0);

const fn srgb(red: u8, green: u8, blue: u8, alpha: f32) -> Color {
    [red as f32 / 255.0, green as f32 / 255.0, blue as f32 / 255.0, alpha]
}
