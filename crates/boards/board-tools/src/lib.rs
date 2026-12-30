//! Turns a wish for a board, such as components in a row, into edits of the board (D146). Nothing here performs I/O.

mod arrange;
mod channels;
mod clean_up;
mod draft;
mod error;
mod extra;
mod fence;
mod figures;
mod geometry;
mod in_the_way;
mod names;
mod part;
mod settled;
mod standing;
mod stitch;
mod under_pad;
mod vias;
mod widen;
mod words;

use allsmith_copper_geometry::Copper;
use allsmith_electronics_model::{Angle, BoardEdit, Length, NetName, Point};
use allsmith_electronics_state::{BoardItem, BoardState};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub use channels::{Channel, Channels, channels};
pub use error::ToolError;
pub use extra::ExtraCosts;
pub use figures::{BoardFigures, ComponentFigures, HoleFigures, NetFigures, TrackFigures, figures};

use settled::Settled;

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
    /// Adds rows of vias wherever a net has copper areas on two layers.
    Stitch {
        net: NetName,
        /// Only within this area, by its `item`.
        area: Option<String>,
        /// From middle to middle. When left out, 3 mm, or twice the width of the vias if that is more.
        spacing: Option<Length>,
    },
    /// Adds vias of a net, usually ground, on both sides of tracks of other nets, as close to them as the rules allow.
    LineWithVias {
        net: NetName,
        /// By their `item`.
        tracks: Vec<String>,
        /// 2 mm when left out.
        spacing: Option<Length>,
    },
    /// Adds vias under a pad that lead its heat to the other layers.
    HeatVias {
        /// Such as `U1.9`, or its `item`.
        pad: String,
        /// 1 mm when left out.
        spacing: Option<Length>,
    },
    /// Removes doubled tracks, loose ends and vias that join nothing, and makes one track of several in one line.
    CleanUp {
        /// All of them when empty.
        #[serde(default)]
        nets: Vec<NetName>,
    },
    /// Makes narrower tracks as wide as this, or as wide as the rules allow in steps of 0.05 mm.
    Widen {
        /// The first one gets the room that several could take.
        nets: Vec<NetName>,
        /// When left out, each track gets as wide as the current of its net class asks for.
        width: Option<Length>,
    },
    /// Moves the names of components on the print, which are their references and values, to places beside them where
    /// they can be read: off pads, holes and other print, and not below another component. No letter stays below 1 mm.
    PlaceNames {
        /// All of them when empty. Hidden names stay hidden.
        #[serde(default)]
        components: Vec<String>,
    },
    /// Lays groups that are wired like these components out in the same way, with tracks, vias and areas. What would
    /// break a rule is left out.
    RepeatChannel {
        /// Those of the group that is finished.
        components: Vec<String>,
        /// One component of each group, which stays where it is. When empty, all groups are laid out, and what stands
        /// for the component with the most pads stays.
        #[serde(default)]
        to: Vec<String>,
    },
}

impl BoardTool {
    /// Whether it goes by the filled areas, which take longer to work out than the rest of a board.
    pub fn needs_areas(&self) -> bool {
        !matches!(
            self,
            Self::Align { .. }
                | Self::Spread { .. }
                | Self::Grid { .. }
                | Self::Circle { .. }
                | Self::PlaceNames { .. }
                | Self::RepeatChannel { .. }
        )
    }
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
    /// What was done, in sentences without a full stop. Empty where `done` tells enough.
    pub summary: Vec<String>,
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

/// What a tool would do to a board as it is now. `copper` is that of the board with its areas. Tools that need them also
/// fill them anew, to see what becomes of them, and give up as soon as the result is no longer wanted.
pub fn work_out(
    state: &BoardState,
    copper: &Copper,
    tool: &BoardTool,
    is_wanted: &(dyn Fn() -> bool + Sync),
) -> Result<Outcome, ToolError> {
    let board = Settled { state, copper, is_wanted };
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
        BoardTool::Stitch { net, area, spacing } => stitch::stitch(board, net, area.as_deref(), *spacing),
        BoardTool::LineWithVias { net, tracks, spacing } => fence::line_with_vias(board, net, tracks, *spacing),
        BoardTool::HeatVias { pad, spacing } => under_pad::heat_vias(board, pad, *spacing),
        BoardTool::CleanUp { nets } => clean_up::clean_up(state, copper, nets),
        BoardTool::Widen { nets, width } => widen::widen(board, nets, *width),
        BoardTool::PlaceNames { components } => names::place_names(state, components, is_wanted),
        BoardTool::RepeatChannel { components, to } => channels::repeat_channel(board, components, to),
    }
}
