use allsmith_doc_model::{Point2, Sheet};

/// On sheets from A4 up. Smaller ones have less of everything.
const TITLE_BLOCK: Point2 = [180.0, 36.0];
const MARGIN: f64 = 10.0;
/// The left margin leaves room for filing holes.
const FILING_MARGIN: f64 = 20.0;
const SMALLEST_FULL_SIDE: f64 = 210.0;

/// `at` is the lower left corner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rectangle {
    pub at: Point2,
    pub size: Point2,
}

/// The border of a sheet and the title block in its lower right corner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SheetFrame {
    /// 1 on sheets from A4 up, and less on smaller ones.
    pub shrink: f64,
    pub border: Rectangle,
    pub title_block: Rectangle,
}

impl SheetFrame {
    pub fn of(sheet: &Sheet) -> Self {
        let shrink = (sheet.width.min(sheet.height) / SMALLEST_FULL_SIDE).min(1.0);
        let (left, margin) = (FILING_MARGIN * shrink, MARGIN * shrink);
        let border = Rectangle { at: [left, margin], size: [sheet.width - left - margin, sheet.height - 2.0 * margin] };
        let size = TITLE_BLOCK.map(|side| side * shrink);
        Self { shrink, border, title_block: Rectangle { at: [sheet.width - margin - size[0], margin], size } }
    }
}
