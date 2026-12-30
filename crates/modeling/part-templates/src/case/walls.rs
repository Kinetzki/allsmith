//! The walls of a case, seen from above.

use allsmith_sketch_outline::Loop;
use allsmith_sketch_tools::{ToolError, outline_offset};

use super::numbers::Numbers;
use crate::{TemplateError, drawing::Drawing, refused, size::Size};

/// How far the ledge reaches under the board (A775).
pub const LEDGE: f64 = 1.0;
/// The solver would work on more of them for seconds.
const MAX_CURVES: usize = 60;

/// A line around the board: how far away from it, and how much its upright edges are rounded. The radius shrinks with
/// the distance, so that a wall is as thick in its corners as everywhere.
pub type Line = [&'static str; 2];

pub const OUTSIDE: Line = ["$gap + $wall", "$corner"];
pub const INSIDE: Line = ["$gap", "max($corner - $wall, 0.1)"];
/// The upper end of the wall is thinner. The lip of the lid stands in what is missing there, so that it takes no room
/// from the board (A902).
pub const RIM: Line = ["$gap + 0.6 * $wall", "max($corner - 0.4 * $wall, 0.1)"];
pub const LIP: Line = ["$gap + 0.6 * $wall - $play", "max($corner - 0.4 * $wall - $play, 0.1)"];

pub struct Walls<'a> {
    /// Of what the walls go around.
    pub outline: &'a Loop,
    pub numbers: &'a Numbers<'a>,
}

impl Walls<'_> {
    /// Whether there is room for all of these lines.
    pub fn check(&self) -> Result<(), TemplateError> {
        let count = self.outline.curves.len();
        if count > MAX_CURVES {
            let reason = format!("works with up to {MAX_CURVES} lines and arcs, but the board has {count} around it");
            return Err(refused("follows_outline", reason));
        }
        [OUTSIDE, RIM, LIP, INSIDE].into_iter().try_for_each(|[distance, _]| {
            let line = outline_offset(self.outline, self.numbers.size(distance).value);
            line.map(|_| ()).map_err(|error| narrow("the walls", error))
        })
    }

    pub fn check_ledge(&self) -> Result<(), TemplateError> {
        outline_offset(self.outline, -LEDGE).map(|_| ()).map_err(|error| narrow("a ledge", error))
    }

    pub fn drawn(&self, height: Size, lines: &[Line]) -> Result<Drawing, TemplateError> {
        let has_corners = self.numbers.size("$corner").value > 0.0;
        let size =
            |[distance, corner]: &Line| (self.numbers.size(distance), has_corners.then(|| self.numbers.size(corner)));
        let lines: Vec<_> = lines.iter().map(size).collect();
        Drawing::on_board(height).around(self.outline, &lines).map_err(|error| narrow("the walls", error))
    }

    /// What is open below the board, while a ledge reaches under its edge.
    pub fn above_floor(&self, height: Size) -> Result<Drawing, TemplateError> {
        let line = (Size::from(-LEDGE), None);
        Drawing::on_board(height).around(self.outline, &[line]).map_err(|error| narrow("a ledge", error))
    }
}

fn narrow(what: &str, error: ToolError) -> TemplateError {
    let reason = match error {
        ToolError::TooNarrow { at: [x, y], .. } | ToolError::Crosses { at: [x, y] } => {
            format!("leaves no room for {what} at ({x:.1}, {y:.1})")
        }
        other => format!("cannot be done: {other}"),
    };
    refused("follows_outline", reason)
}
