//! Making, changing and reading boards.

mod arrange;
mod edits;
mod reading;
mod tools;

use std::sync::Arc;

use allsmith_doc_model::{BoardId, CircuitId, Command};
use allsmith_electronics_model::{Board, BoardOutline, Shape};
use allsmith_session::CheckedItem;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{
    changes,
    checks::Earlier,
    tool::{Outcome, Tool},
    workspace::Workspace,
};

const ADD_BOARD: &str = "\
Adds a board and returns its id as `board`. With a `circuit` it carries that schematic: every component with a \
footprint is on the board and follows the schematic from then on. A schematic has one board. `outline` is a list of \
closed shapes in millimetres: the one around all others is the edge, those inside are cut out. Give the board an \
outline before you place components. Continue with edit_board.

Example: add_board {base_revision, name: \"Blinker\", circuit: \"<uuid>\", outline: [{type: \"rectangle\", from: [0, 0], \
to: [50, 30]}]}";

const EDIT_BOARD: &str = "\
Changes a board by a list of `edits`, applied in order as one change or not at all. Positions are millimetres with y \
pointing up, seen from the front, also for the back.

- `place` puts a component somewhere, called by its reference. `at` is the origin of its footprint, `angle` counts \
degrees counterclockwise, `side` is front or back. `place_text` does it with its reference or value, or hides them.
- `add_track` lays copper straight through all `points`. F.Cu is the front, B.Cu the back, In1.Cu and so on lie \
between. Begin and end in the middle of a pad, get_board lists them. `add_via` joins the layers at a point.
- `add_area` fills an outline or the whole board, for ground and supplies. It makes way for everything else by itself.
- `add_footprint` is for holes and the like, components come from the schematic. `set_height` says how high a \
component is that has no 3D shape.
- `set_class` sets clearance, width, via size and current for some nets, `set_minimums` what holds for all.
- `move` takes several things along as if they were one: turned, then flipped, then moved `by`. Only what you name goes \
along, also tracks and vias.
- `delete` and the edits that begin with `change_` take the `item` names of get_board. What a change leaves out stays.

A new, moved or changed track or via that breaks a rule is refused with RULE_BROKEN. The details say which `edit` it was, what is in the \
way, and which distance was measured and needed. What a change makes wrong elsewhere is kept: `checks` counts the \
errors of board and schematic and shows the `new` ones. `open_connections` still need copper.

Two components, the track between them, and ground on the back:
edits: [{type: \"place\", component: \"R1\", at: [10, 15]}, {type: \"place\", component: \"R2\", at: [20, 15]}, {type: \
\"add_track\", net: \"MID\", layer: \"F.Cu\", points: [[10.825, 15], [19.175, 15]]}, {type: \"add_area\", net: \"GND\", \
layers: [\"B.Cu\"]}]";

const ARRANGE_BOARD: &str = "\
Suggests places for components: connected ones near each other, inside the outline, none overlapping. This is a start, \
move on from there with edit_board. Set the outline, and place what has to stand somewhere, such as connectors and \
holes, before you call it. `components` names those to place by reference, also if they have a place already. When left \
out, all without a place get one. Locked components stay where they are, and tracks do not follow. It takes up to 10 \
seconds, and the same board always gives the same result.

The reply counts the `placed` ones and names those `without_room`. They stay beside the board.

Example: arrange_board {base_revision, board: \"<uuid>\", components: [\"U1\", \"C1\", \"C2\"]}";

const USE_BOARD_TOOL: &str = "\
Does as one change what would take edit_board many edits. `tool` says what:
- align puts edges of components in one line, or middles: `to` left, right, top, bottom, column (middles above each \
other) or row (beside each other). The outermost component gives the line.
- spread leaves equal gaps `along` x, or along y from the top down. The two outermost stay. With a `gap` only the \
first one stays, and the others follow.
- grid fills rows from the top left in the order of the references, R2 before R10. circle sets them at equal angles.
- repeat_channel gives groups that are wired like these components the same places, tracks, vias and areas. `to` names \
one component of each, which stays. get_board lists such `channels`.
- stitch joins the copper areas of a net on several layers with rows of vias. line_with_vias sets vias of a net such \
as GND on both sides of tracks of others, heat_vias under a pad.
- clean_up removes doubled tracks, loose ends and vias that join nothing. widen makes tracks wider as far as there is \
room. Without a `width` it goes by the current of the net class.
- place_names moves the printed names of components, or of all, to places where they can be read.

Components are named by reference, tracks and areas by `item`. Edges and gaps are those of courtyards. Without sizes a \
grid or circle is as small as they fit with 0.5 mm between them. Locked ones stay, others line up with them. \
Tracks do not follow, so arrange before you lay them. Nothing new breaks a rule.

`done` names what was moved, changed or added, `summary` counts it. `left_out` tells what was not done and why, \
`to_check` what to look at, such as components that overlap now, which is not prevented, and `not_judged` components \
without a courtyard and nets without a current.

Examples:
use_board_tool {base_revision, board: \"<uuid>\", tool: {type: \"align\", components: [\"R1\", \"R2\"], to: \
\"bottom\"}}
use_board_tool {base_revision, board: \"<uuid>\", tool: {type: \"clean_up\", nets: [\"OUT\"]}}";

const GET_BOARD: &str = "\
Shows a board, its rules and the current `revision`. `list` selects what to show:
- components (when left out): reference, value, footprint, position, and `height` if somebody has entered one. Those \
that are not `placed` yet lie beside the board. Footprints without a component have an `item`.
- pads: middle, size, net and layers of each. Tracks begin and end here.
- nets: the pads of each, and its net class if it has one. The classes stand among the rules. `length` is that of its \
tracks and of the way through its `vias`. Copper areas are not in it, `has_areas` says that there are some.
- open: the connections that still need copper, from point to point.
- tracks, vias, areas, texts, drawings: each with the `item` that edits take. For an area, `filled` gives the \
square millimetres of copper on each layer. The texts with `which` belong to components, `place_text` moves them.
- outline: the shapes of the edge and the cutouts.
- figures: size and area of the board, how many components, tracks, vias and holes there are, the finest track, and \
what JLCPCB charges extra for.
- channels: groups that are wired like `components`, such as the parts around one of several motor drivers. `pairs` \
are a chosen one and its like, `unlike` tells where such a group was looked for in vain. use_board_tool lays them out.

`of` narrows components, pads and texts to one reference, the others to one net. A long list goes on with `start` set \
to the `next_start` of the reply. What is wrong with a board is told by get_problems.

Example: get_board {board: \"<uuid>\", list: \"pads\", of: \"R1\"}";

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct AddBoard {
    /// The `revision` of the last result you read.
    base_revision: u64,
    name: String,
    circuit: Option<CircuitId>,
    #[serde(default)]
    outline: Vec<Shape>,
    /// 2 when left out.
    copper_layers: Option<u8>,
}

pub fn tools() -> Vec<Tool> {
    vec![
        Tool::design("add_board", ADD_BOARD, add_board).additive(),
        Tool::design("edit_board", EDIT_BOARD, edits::edit_board),
        Tool::design("arrange_board", ARRANGE_BOARD, arrange::arrange_board),
        Tool::design("use_board_tool", USE_BOARD_TOOL, tools::use_board_tool),
        Tool::reading("get_board", GET_BOARD, reading::get_board),
    ]
}

fn add_board(workspace: &mut dyn Workspace, arguments: AddBoard) -> Outcome {
    let AddBoard { base_revision, name, circuit, outline, copper_layers } = arguments;
    let id = BoardId::new();
    let mut board = Board::new(id, name, circuit);
    if !outline.is_empty() {
        board.outline = BoardOutline::Own { shapes: outline };
    }
    board.copper_layers = copper_layers.unwrap_or(board.copper_layers);
    let earlier = match circuit {
        Some(circuit) => Earlier::around(&workspace.view(), CheckedItem::Circuit(circuit))?,
        None => Earlier::default(),
    };
    let outcome = workspace.apply(base_revision, vec![Command::AddBoard { board: Arc::new(board) }])?;
    let after = workspace.view();
    let mut reply = changes::describe(&after.snapshot(), &outcome, vec![("board", json!(id))])?;
    earlier.compare(&after, &outcome, &mut reply)?;
    Ok(reply)
}
