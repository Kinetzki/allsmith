//! What is drawn where on the sheet, in paper millimetres from the lower-left corner.

mod notes;
mod projection_symbol;
mod text;
mod title_block;
mod views;

use std::f64::consts::TAU;

use allsmith_doc_model::Point2;
use allsmith_lettering::Font;
use allsmith_sheet_model::RenderedSheet;

use crate::EncodeError;

pub struct Page {
    pub width: f64,
    pub height: f64,
    pub items: Vec<Primitive>,
}

pub enum Primitive {
    Line { layer: Layer, points: Vec<Point2>, is_closed: bool },
    Triangle { layer: Layer, corners: [Point2; 3] },
    Text(Text),
}

/// One line of text without control characters.
pub struct Text {
    pub layer: Layer,
    /// Left end or middle of the baseline.
    pub at: Point2,
    pub anchor: Anchor,
    /// Height of a capital.
    pub height: f64,
    pub content: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    Left,
    Middle,
}

/// Lines that belong together and share a pen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    Border,
    TitleBlock,
    Visible,
    Smooth,
    Hidden,
    Hatch,
    Dimensions,
    CuttingLines,
    CuttingEnds,
    Notes,
}

pub struct Pen {
    pub width: f64,
    /// Lengths of dashes and spaces in turn. Empty for a solid line.
    pub dashes: &'static [f64],
}

impl Layer {
    pub const ALL: [Self; 10] = [
        Self::Border,
        Self::TitleBlock,
        Self::Visible,
        Self::Smooth,
        Self::Hidden,
        Self::Hatch,
        Self::Dimensions,
        Self::CuttingLines,
        Self::CuttingEnds,
        Self::Notes,
    ];

    /// The line weights of ISO 128: outlines and the ends of cutting lines are twice as thick as everything else.
    pub fn pen(self) -> Pen {
        match self {
            Self::Border | Self::Visible | Self::CuttingEnds => Pen { width: 0.5, dashes: &[] },
            Self::Hidden => Pen { width: 0.25, dashes: &[3.0, 1.5] },
            Self::CuttingLines => Pen { width: 0.25, dashes: &[6.0, 1.0, 0.5, 1.0] },
            Self::Hatch => Pen { width: 0.18, dashes: &[] },
            Self::TitleBlock | Self::Smooth | Self::Dimensions | Self::Notes => Pen { width: 0.25, dashes: &[] },
        }
    }
}

impl Page {
    pub fn lay_out(sheet: &RenderedSheet, font: &Font) -> Result<Self, EncodeError> {
        let (width, height) = (sheet.sheet.width, sheet.sheet.height);
        if ![width, height, sheet.sheet.scale].iter().all(|value| value.is_finite() && *value > 0.0) {
            return Err(EncodeError::Failed("the sheet's width, height and scale must be above 0".to_owned()));
        }
        let mut page = Self { width, height, items: Vec::new() };
        for view in &sheet.views {
            views::draw(&mut page, view, font);
        }
        for note in &sheet.notes {
            notes::draw_note(&mut page, note);
        }
        title_block::draw(&mut page, &sheet.sheet, sheet.units, &sheet.title_block, font);
        if let Some(parts_list) = &sheet.parts_list {
            notes::draw_parts_list(&mut page, parts_list, font);
        }
        if page.items.iter().all(Primitive::is_finite) {
            Ok(page)
        } else {
            Err(EncodeError::Failed("the sheet contains invalid coordinates".to_owned()))
        }
    }

    fn line(&mut self, layer: Layer, points: impl Into<Vec<Point2>>) {
        self.items.push(Primitive::Line { layer, points: points.into(), is_closed: false });
    }

    fn outline(&mut self, layer: Layer, points: impl Into<Vec<Point2>>) {
        self.items.push(Primitive::Line { layer, points: points.into(), is_closed: true });
    }

    fn rectangle(&mut self, layer: Layer, [x, y]: Point2, [width, height]: Point2) {
        self.outline(layer, [[x, y], [x + width, y], [x + width, y + height], [x, y + height]]);
    }

    fn circle(&mut self, layer: Layer, [x, y]: Point2, radius: f64) {
        let point = |step: u32| {
            let (sin, cos) = (TAU * f64::from(step) / 48.0).sin_cos();
            [x + radius * cos, y + radius * sin]
        };
        self.outline(layer, (0..48).map(point).collect::<Vec<_>>());
    }

    /// `direction` is the way that it points, 1 long.
    fn arrowhead(&mut self, layer: Layer, [x, y]: Point2, [dx, dy]: Point2, length: f64) {
        let back = [x - dx * length, y - dy * length];
        let half_width = length / 6.0;
        let corners = [
            [x, y],
            [back[0] - dy * half_width, back[1] + dx * half_width],
            [back[0] + dy * half_width, back[1] - dx * half_width],
        ];
        self.items.push(Primitive::Triangle { layer, corners });
    }

    fn text(&mut self, layer: Layer, at: Point2, anchor: Anchor, height: f64, content: String) {
        if !content.is_empty() {
            self.items.push(Primitive::Text(Text { layer, at, anchor, height, content }));
        }
    }
}

impl Primitive {
    fn is_finite(&self) -> bool {
        let points = match self {
            Self::Line { points, .. } => points.as_slice(),
            Self::Triangle { corners, .. } => corners,
            Self::Text(text) => std::slice::from_ref(&text.at),
        };
        points.iter().flatten().all(|value| value.is_finite())
    }
}
