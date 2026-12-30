//! The laid-out 2D sheet that the engine produces and the exporter encodes.
//!
//! All coordinates are millimetres on the paper from the sheet's lower-left corner.

use std::collections::BTreeMap;

use allsmith_doc_model::{DimensionId, DisplayUnits, InstanceId, Point2, Point3, Sheet, TitleBlock, Transform, ViewId};
use serde::Serialize;
use ts_rs::TS;

/// Height of a capital in dimension text. Dimension lines leave a gap for text of this size.
pub const DIMENSION_TEXT_HEIGHT: f64 = 3.5;
/// From the middle of one row of a dimension's text to that of the next.
pub const ROW_PITCH: f64 = 5.6;
/// Between two pieces of a row.
pub const PIECE_GAP: f64 = 0.8;
/// Height of a capital in two numbers that stand above each other.
pub const SMALL_TEXT_HEIGHT: f64 = 2.5;
/// Between those two numbers.
pub const STACK_GAP: f64 = 1.0;
/// Arrowheads are this long and a third as wide.
pub const ARROW_LENGTH: f64 = 3.0;
/// Height of a capital in the label of a cutting line.
pub const CUTTING_LABEL_HEIGHT: f64 = 5.0;

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct RenderedSheet {
    pub sheet: Sheet,
    /// What the lengths in dimension texts are given in. Everything else stays in millimetres.
    pub units: DisplayUnits,
    pub title_block: TitleBlock,
    pub views: Vec<RenderedView>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct RenderedView {
    pub id: ViewId,
    pub name: String,
    pub position: Point2,
    /// `None` when the view cannot be planned, such as without its parent.
    pub axes: Option<ViewAxes>,
    pub outcome: ViewOutcome,
}

/// The model directions that point right and up on the paper, each of length 1.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct ViewAxes {
    pub right: Point3,
    pub up: Point3,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum ViewOutcome {
    Drawn {
        /// Where the model's origin lies on the paper. Every other model point is found from here
        /// along the view's axes, times the sheet's scale.
        model_origin: Point2,
        /// Where the view shows each instance of an assembly. In an exploded view that is not where it stands.
        placements: BTreeMap<InstanceId, Transform>,
        visible: Vec<Vec<Point2>>,
        hidden: Vec<Vec<Point2>>,
        /// Visible edges where two faces join smoothly.
        smooth: Vec<Vec<Point2>>,
        /// Outlines of cut faces, each with its outer loop first.
        cut_faces: Vec<Vec<Vec<Point2>>>,
        /// Hatch segments inside the cut faces.
        hatch: Vec<[Point2; 2]>,
        dimensions: Vec<RenderedDimension>,
        /// Where sections of this view cut it.
        cutting_lines: Vec<CuttingLine>,
    },
    Failed {
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct RenderedDimension {
    pub id: DimensionId,
    /// The middle of all rows of the text, which is always horizontal.
    pub text_at: Point2,
    pub outcome: DimensionOutcome,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum DimensionOutcome {
    Value {
        /// Millimetres or degrees, measured on the model.
        value: f64,
        /// In one line, such as `⌀8`, `45°` or `40 +0.2/−0.1`.
        text: String,
        /// The same as it is printed, from top to bottom and from left to right.
        rows: Vec<Vec<TextPiece>>,
        /// Extension, dimension and leader lines.
        lines: Vec<[Point2; 2]>,
        /// Tip position and unit direction of each arrowhead.
        arrows: Vec<[Point2; 2]>,
    },
    /// No number is shown, because the measured shape is gone or this view does not show the value.
    Dangling { reason: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum TextPiece {
    Plain {
        text: String,
    },
    /// Two small numbers above each other, such as the limits of a size.
    Stacked {
        upper: String,
        lower: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct CuttingLine {
    pub section: ViewId,
    /// Stands at both ends, such as `A` for section A-A. Empty when the section has no name.
    pub label: String,
    pub line: [Point2; 2],
    pub ends: [CuttingLineEnd; 2],
}

/// One end of a cutting line, with an arrow that points the way the section looks.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct CuttingLineEnd {
    /// Lies over the line and is wider.
    pub stroke: [Point2; 2],
    /// Runs from the label to the arrowhead.
    pub shaft: [Point2; 2],
    /// The tip comes first.
    pub head: [Point2; 3],
    /// The middle of the label, which is always horizontal.
    pub label_at: Point2,
}
