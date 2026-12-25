//! KiCad's stroke font: turns text into the lines that a pen draws.
//!
//! Sizes and places are KiCad's to the nanometre, so a text covers the same surface in both programs. The factors
//! come from `font.cpp`, `stroke_font.cpp` and `font_metrics.h` of KiCad 10.

mod glyphs;
mod markup;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use markup::Run;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Horizontal {
    Left,
    #[default]
    Center,
    Right,
}

impl Horizontal {
    pub fn opposite(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Center => Self::Center,
            Self::Right => Self::Left,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Vertical {
    Top,
    #[default]
    Center,
    Bottom,
}

impl Vertical {
    pub fn opposite(self) -> Self {
        match self {
            Self::Top => Self::Bottom,
            Self::Center => Self::Center,
            Self::Bottom => Self::Top,
        }
    }
}

/// In millimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    pub width: f64,
    pub height: f64,
    pub pen: f64,
    pub italic: bool,
    pub horizontal: Horizontal,
    pub vertical: Vertical,
}

const ITALIC_TILT: f64 = 1.0 / 8.0;
const LINE_PITCH: f64 = 1.68 * 0.9583;
const FIRST_LINE: f64 = 1.17;
const OVERBAR_HEIGHT: f64 = 1.23;
const OVERBAR_TRIM: f64 = 0.1;
const TAB_COLUMNS: u32 = 4;

/// The lines of the text around the anchor at the origin, y up. A line with one point is a dot.
pub fn strokes(text: &str, layout: &Layout) -> Vec<Vec<[f64; 2]>> {
    let lines: Vec<Line> = text.split_terminator('\n').map(|line| Line::new(line, layout)).collect();
    let pitch = layout.height * LINE_PITCH;
    let height = layout.height * FIRST_LINE + pitch * lines.len().saturating_sub(1) as f64;
    // KiCad moves text a little against its anchor, by parts of the pen's width.
    let margin = layout.pen / 1.52;
    let baseline = layout.height - layout.pen * 0.052;
    let first = match layout.vertical {
        Vertical::Top => baseline,
        Vertical::Center => baseline - height / 2.0,
        Vertical::Bottom => baseline - height,
    };
    let placed = lines.into_iter().enumerate().flat_map(|(index, line)| {
        let x = match layout.horizontal {
            Horizontal::Left => margin,
            Horizontal::Center => -line.width / 2.0,
            Horizontal::Right => -(line.width + margin),
        };
        let y = first + pitch * index as f64;
        line.strokes.into_iter().map(move |stroke| stroke.into_iter().map(|[a, b]| [a + x, -(b + y)]).collect())
    });
    placed.collect()
}

/// One line of text from the left end of its baseline, y down as in the font.
struct Line {
    strokes: Vec<Vec<[f64; 2]>>,
    width: f64,
}

impl Line {
    fn new(text: &str, layout: &Layout) -> Self {
        let mut line = Self { strokes: Vec::new(), width: 0.0 };
        for run in markup::runs(text) {
            line.write(&run, layout);
        }
        line
    }

    fn write(&mut self, run: &Run, layout: &Layout) {
        let start = self.width;
        for bar in &run.children {
            self.write(bar, layout);
        }
        let factor = run.level.size();
        let (width, height) = (layout.width * factor, layout.height * factor);
        let raised = height * run.level.offset();
        let tilt = if layout.italic { ITALIC_TILT } else { 0.0 };
        let mut column = 0;
        for character in run.text.chars() {
            if character == '\t' {
                column = self.tab(column, start, layout);
                continue;
            }
            let glyph = glyphs::of(character);
            let x = self.width;
            self.strokes.extend(glyph.strokes().map(|stroke| {
                stroke.map(|[a, b]| [x + a * width - b * height * tilt, raised + b * height]).collect::<Vec<_>>()
            }));
            self.width += glyph.advance() * width;
            column += 1;
        }
        if run.overbar {
            let (trim, y) = (layout.width * OVERBAR_TRIM, -layout.height * OVERBAR_HEIGHT);
            self.strokes.push(vec![[start + trim, y], [self.width - trim, y]]);
        }
    }

    /// Moves on to the next column that is a multiple of four, counted in widths of a letter.
    fn tab(&mut self, column: u32, start: f64, layout: &Layout) -> u32 {
        let space = glyphs::of(' ').advance();
        let mut next = (column / TAB_COLUMNS + 1) * TAB_COLUMNS - 1;
        let mut x = start + layout.width * (f64::from(next) + space);
        while x <= self.width {
            next += TAB_COLUMNS;
            x += layout.width * f64::from(TAB_COLUMNS);
        }
        self.width = x;
        next + 1
    }
}
