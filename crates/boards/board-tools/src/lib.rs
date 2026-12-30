//! Turns a wish for a board, such as components in a row, into edits of the board (D146). Nothing here performs I/O.

mod arrange;
mod error;
mod extra;
mod figures;
mod part;
mod standing;

use allsmith_electronics_model::{Angle, BoardEdit, Length, Point};
use allsmith_electronics_state::{BoardItem, BoardState};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub use error::ToolError;
pub use extra::ExtraCosts;
pub use figures::{BoardFigures, ComponentFigures, HoleFigures, NetFigures, TrackFigures, figures};

/// Something to do on a board. Lengths are in millimetres, angles in degrees counterclockwise. Components are named by
/// their references, or by the names that scenes give them. Locked ones stay where they are.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum BoardTool {
    /// Moves components until their courtyards touch one line, or until their middles lie on it.
    Align { components: Vec<String>, to: AlignTo },
    /// Leaves equal gaps between the courtyards of components.
    Spread {
        components: Vec<String>,
        along: Along,
        /// When left out, the two outermost stay and the others are spread between them. Otherwise the one on the left or
        /// on top stays, and the others follow.
        gap: Option<Length>,
    },
    /// Sets components in rows from left to right, in the order of their references.
    Grid {
        components: Vec<String>,
        columns: u32,
        /// From middle to middle. When left out, the width of the largest courtyard and 0.5 mm.
        across: Option<Length>,
        /// The same from row to row, with the height of the largest courtyard.
        down: Option<Length>,
        /// The middle of the first component, which is at the top left. It stays where it is when this is left out.
        at: Option<Point>,
    },
    /// Sets components on a circle at equal angles, in the order of their references.
    Circle {
        components: Vec<String>,
        /// When left out, the middle of where they stand now.
        center: Option<Point>,
        /// From the centre to the middles of the components. When left out, as small as they fit with 0.5 mm between them.
        radius: Option<Length>,
        /// Where the first one stands, seen from the centre. 0 is on its right, 90 above it.
        #[serde(default)]
        start: Angle,
        #[serde(default)]
        clockwise: bool,
        /// Whether they turn along with the circle, so that all stand to its centre as the first one does.
        #[serde(default = "turning_by_default")]
        turn: bool,
    },
}

fn turning_by_default() -> bool {
    true
}

/// What components have in common once they are aligned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum AlignTo {
    /// The left edge of their courtyards.
    Left,
    Right,
    Top,
    Bottom,
    /// Their middles stand above each other.
    Column,
    /// Their middles stand beside each other.
    Row,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Along {
    /// From left to right.
    X,
    /// From top to bottom.
    Y,
}

/// What comes of a tool.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Outcome {
    /// For one change. Empty when there is nothing to do.
    pub edits: Vec<BoardEdit>,
    /// What the edits change or add.
    pub done: Vec<BoardItem>,
    /// What the tool was asked for and did not do.
    pub left_out: Vec<Remark>,
    /// What somebody should look at now.
    pub to_check: Vec<Remark>,
    /// What nobody has looked at.
    pub not_judged: Vec<Remark>,
}

/// `what` and `reason` make one sentence, such as `R3` and `is locked and stays where it is`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Remark {
    /// Where to look, by the names that scenes give them.
    pub items: Vec<String>,
    pub what: String,
    pub reason: String,
}

/// What a tool would do to a board as it is now.
pub fn work_out(state: &BoardState, tool: &BoardTool) -> Result<Outcome, ToolError> {
    match tool {
        BoardTool::Align { components, to } => arrange::align(state, components, *to),
        BoardTool::Spread { components, along, gap } => arrange::spread(state, components, *along, *gap),
        BoardTool::Grid { components, columns, across, down, at } => {
            let grid = arrange::Grid { columns: *columns, across: *across, down: *down, at: *at };
            arrange::grid(state, components, &grid)
        }
        BoardTool::Circle { components, center, radius, start, clockwise, turn } => {
            let circle = arrange::Circle { center: *center, radius: *radius, start: *start, clockwise: *clockwise };
            arrange::circle(state, components, &circle, *turn)
        }
    }
}
