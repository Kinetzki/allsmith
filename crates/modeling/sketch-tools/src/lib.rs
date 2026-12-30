//! Turns a wish for a sketch, such as a rounded corner, into a changed sketch (D146). Nothing here performs I/O.
//!
//! What a tool draws carries rules, so that it holds its shape, and its sizes stand in it as numbers (A726).

mod corner;
mod draft;
mod edits;
mod error;
mod mirror;
mod offset;
mod plane;
mod shapes;
mod track;
mod trim;

use allsmith_doc_model::{ConstraintId, EntityId, Point2, Sketch, SketchEdit};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub use error::ToolError;
pub use offset::outline_offset;

use draft::Draft;

/// Something to draw or change in a sketch. Lengths are in millimetres, places in the plane of the sketch.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum SketchTool {
    /// A slot with round ends around `from` and `to`.
    Slot {
        from: SketchPlace,
        to: SketchPlace,
        width: f64,
        /// Draws lines that only help to place something.
        #[serde(default)]
        construction: bool,
    },
    /// A regular polygon with 3 to 50 sides.
    Polygon {
        center: SketchPlace,
        sides: u32,
        /// The size across its flats: the circle that fits into it has this diameter.
        across: f64,
        /// In degrees, the direction from the centre to the middle of a side. With 90 one side lies level on top.
        #[serde(default)]
        angle: f64,
        /// Draws lines that only help to place something.
        #[serde(default)]
        construction: bool,
    },
    /// Rounds the corner in which two curves end.
    RoundCorner { point: EntityId, radius: f64 },
    /// Cuts the corner off, at this distance from it on both curves.
    BevelCorner { point: EntityId, size: f64 },
    /// Takes the piece of a curve away on which `at` lies, up to the next curves that cross it.
    Trim { curve: EntityId, at: Point2 },
    /// Draws one closed outline, or one open chain of lines and arcs, again beside itself.
    Offset {
        curves: Vec<EntityId>,
        /// Above 0 is outside of an outline, and to the left of an open chain, which runs from its first curve on.
        distance: f64,
        /// Joins the ends of an open chain with those of its copy, which makes a wall.
        #[serde(default)]
        closed: bool,
    },
    /// Draws a copy behind the line that follows its original.
    Mirror { entities: Vec<EntityId>, line: EntityId },
}

/// What a shape is drawn around.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(untagged)]
#[serde(expecting = "a place has to be [x, y], or the id of a point")]
#[ts(export)]
pub enum SketchPlace {
    At(Point2),
    /// A point of the sketch. The shape stays on it.
    Point(EntityId),
}

/// What a tool made of a sketch.
#[derive(Debug, Clone, PartialEq)]
pub struct Drawn {
    pub sketch: Sketch,
    /// Rules that had to go, because what they were about is gone.
    pub dropped: Vec<ConstraintId>,
}

impl Drawn {
    /// What makes this out of the sketch as it was.
    pub fn edits(&self, before: &Sketch) -> Vec<SketchEdit> {
        edits::between(before, &self.sketch)
    }
}

/// The sketch as it is after the tool was used.
pub fn draw(sketch: &Sketch, tool: &SketchTool) -> Result<Drawn, ToolError> {
    let mut draft = Draft::of(sketch);
    match tool {
        SketchTool::Slot { from, to, width, construction } => {
            shapes::slot(&mut draft, *from, *to, *width, *construction)?;
        }
        SketchTool::Polygon { center, sides, across, angle, construction } => {
            shapes::polygon(&mut draft, *center, *sides, *across, *angle, *construction)?;
        }
        SketchTool::RoundCorner { point, radius } => corner::round(&mut draft, *point, *radius)?,
        SketchTool::BevelCorner { point, size } => corner::bevel(&mut draft, *point, *size)?,
        SketchTool::Trim { curve, at } => trim::trim(&mut draft, *curve, *at)?,
        SketchTool::Offset { curves, distance, closed } => {
            offset::offset(&mut draft, curves, *distance, *closed)?;
        }
        SketchTool::Mirror { entities, line } => mirror::mirror(&mut draft, entities, *line)?,
    }
    Ok(draft.finished(sketch))
}

/// The largest size that fits, when one that is hardly larger than `fitting` does and `too_large` does not.
fn largest_fit(mut fitting: f64, mut too_large: f64, fits: impl Fn(f64) -> bool) -> f64 {
    for _ in 0..50 {
        let middle = (fitting + too_large) / 2.0;
        *(if fits(middle) { &mut fitting } else { &mut too_large }) = middle;
    }
    fitting
}
