use allsmith_sheet_model::{DIMENSION_TEXT_HEIGHT, PIECE_GAP, ROW_PITCH, SMALL_TEXT_HEIGHT, STACK_GAP, TextPiece};
use glam::{DVec2, dvec2};

use crate::{area::Area, text::Row};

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
        Self::with_margin(centre, dvec2(width(text, height), height))
    }

    pub fn around_rows(centre: DVec2, rows: &[Row]) -> Self {
        let widest = rows.iter().map(row_width).fold(0.0, f64::max);
        let is_stacked = |piece: &TextPiece| matches!(piece, TextPiece::Stacked { .. });
        let has_stack = rows.iter().any(|row| row.0.iter().any(is_stacked));
        let tallest = if has_stack { 2.0 * SMALL_TEXT_HEIGHT + STACK_GAP } else { DIMENSION_TEXT_HEIGHT };
        let below_the_first = ROW_PITCH * rows.len().saturating_sub(1) as f64;
        Self::with_margin(centre, dvec2(widest, below_the_first + tallest))
    }

    fn with_margin(centre: DVec2, size: DVec2) -> Self {
        Self { centre, half: size / 2.0 + MARGIN }
    }

    pub fn area(&self) -> Area {
        Area { low: self.centre - self.half, high: self.centre + self.half }
    }

    /// Distance from the centre to the border along a unit direction.
    pub fn reach(&self, direction: DVec2) -> f64 {
        let to_border = self.half / direction.abs();
        to_border.min_element()
    }
}

fn width(text: &str, height: f64) -> f64 {
    text.chars().count() as f64 * CHARACTER_WIDTH * height
}

fn row_width(Row(pieces): &Row) -> f64 {
    let widths = pieces.iter().map(|piece| match piece {
        TextPiece::Plain { text } => width(text, DIMENSION_TEXT_HEIGHT),
        TextPiece::Stacked { upper, lower } => width(upper, SMALL_TEXT_HEIGHT).max(width(lower, SMALL_TEXT_HEIGHT)),
    });
    widths.sum::<f64>() + PIECE_GAP * pieces.len().saturating_sub(1) as f64
}
