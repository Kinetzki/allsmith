//! Every colour and line width that no scene brings along. Colours are sRGB with alpha.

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

/// Where a section goes through the surface of a body. It covers the ends of edges that are cut there.
pub(crate) const CUT: LineStyle = LineStyle { lift: 2.0, ..EDGE };

pub(crate) const HOVER_FACE: Color = srgb(0xFF, 0xB0, 0x2E, 0.45);
pub(crate) const HOVER_EDGE: LineStyle = LineStyle { color: srgb(0xF0, 0x8C, 0x00, 1.0), width: 3.5, lift: 4.0 };
pub(crate) const SELECTED_FACE: Color = srgb(0x1C, 0x7E, 0xF2, 0.6);
pub(crate) const SELECTED_EDGE: LineStyle = LineStyle { color: srgb(0x0B, 0x5F, 0xD0, 1.0), width: 3.5, lift: 4.0 };

/// What a flat view shows before it has a scene.
pub(crate) const PAPER: [u8; 4] = [0xFF; 4];
pub(crate) const SELECTED_ITEM: Color = srgb(0x40, 0x9C, 0xFF, 0.75);
pub(crate) const HOVER_ITEM: Color = srgb(0xFF, 0xB0, 0x2E, 0.6);
/// How much of everything that is not lit is lost in the background.
pub(crate) const DIMMED: f32 = 0.75;
/// The part of a highlight's alpha that is left for surfaces on light paper. The texts of a page lie on its symbols,
/// often in items of their own, and must stay readable while the symbol is highlighted.
pub(crate) const HIGHLIGHT_ON_PAPER: f32 = 0.4;
/// CSS pixels that a highlighted stroke is wider than usual.
pub(crate) const HIGHLIGHT_GROWTH: f32 = 1.0;
/// Faint, but neither paper nor a dark board nor the colour of a layer comes close to it.
pub(crate) const GRID_POINT: Color = srgb(0x84, 0x84, 0x84, 0.6);

pub(crate) const AXIS_X: Color = srgb(0xD9, 0x3A, 0x3A, 1.0);
pub(crate) const AXIS_Y: Color = srgb(0x2F, 0x9E, 0x44, 1.0);
pub(crate) const AXIS_Z: Color = srgb(0x2B, 0x6C, 0xD4, 1.0);

const fn srgb(red: u8, green: u8, blue: u8, alpha: f32) -> Color {
    [red as f32 / 255.0, green as f32 / 255.0, blue as f32 / 255.0, alpha]
}
