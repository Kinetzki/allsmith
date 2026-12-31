//! 3D shapes that somebody puts on footprints.

use std::path::PathBuf;

use allsmith_doc_model::BoardId;
use allsmith_electronics_model::{Axis, FootprintId, LibraryRef, ShapePlace};
use allsmith_session::{
    Actor, MissingShape, PlacedShape, ProjectView, ShapeRequest, ShapeTurn, SimilarPart, SimilarRequest,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{
    assemblies::component_name,
    electronic_parts::{footprint_called, footprint_name, users_of},
};
use crate::{
    AgentTools, ToolOutput, changes, errors, pages,
    tool::{Outcome, Tool},
};

const FIND_SHAPES: &str = "\
Tells which components on a `board` have no 3D shape of their own and why, by footprint: `first` has the first of them, \
`total` says how many footprints it are. Until they have a shape, a simple body stands in for them, or the shape of a \
similar part, which `stands_in` names. It waits until 3D shapes are loaded, but for 45 seconds at most.

`similar` lists footprints of KiCad whose 3D shapes fit on the pads and the outline, the best first. With `same_body`, \
only the pad below the body or its vias differ. Without it, the real part can be higher or lower. Three at most are \
listed, and `more_similar` says how many there are besides. Give one `footprint` instead of a board to see all of them, \
each with its `height` in mm, also for a footprint that has a shape already.

Then use add_shape with `similar`, or with the `path` of a STEP file, for instance from the manufacturer. Where a \
similar part stands in, check_interference lists the component under `uncertain_heights` until somebody has entered how \
high the real one is, with edit_board, set_height.

Example: find_shapes {board: \"<uuid>\"}";

const ADD_SHAPE: &str = "\
Puts a 3D shape on a footprint that the project uses, for instance the manufacturer's STEP file of a part that KiCad \
has no shape for. All components with this footprint show it: on the board in 3D, in assemblies, in the check for \
interference and in STEP files. Shapes that the footprint has already stay, at most 10 in all.

`footprint` as get_board shows it. `path` is a .step or .stp file inside the project folder. It is copied into the \
project. Say in `source` where the file comes from, best with the address of the page, and in `license` what its \
license allows, so that the user knows whether it may be passed on.

Instead of `path`, `similar` names a footprint of KiCad from find_shapes, whose shape then stands in.

allsmith sets the shape down on the footprint: pins in their holes or feet on their pads, and the outline on the drawn \
one. The reply has this `place`: its `offset` in mm, its `rotation` in degrees and its `scale`, as KiCad counts them. \
`other_places` come into question as well, the better ones first. `shape` is its number on the footprint, counted from \
0, and `used_by` lists the components that show it.

A shape can stand turned or upside down, and allsmith cannot tell. Look at it with render_view, and ask the user to \
check it, too. When it stands wrong, use turn_shape.

Example: add_shape {base_revision, footprint: \"Button_Switch_THT:SW_PUSH_6mm\", path: \"vendor/switch.step\", source: \
\"downloaded by the user\"}";

const TURN_SHAPE: &str = "\
Sets a 3D shape down on its footprint in another way, when render_view shows it turned, upside down or on its side.

`footprint` as get_board shows it. Without `about` the shape goes on to the next of the places that come into \
question, and from the last of them to the first. With `about` it turns by 90 degrees about that axis of the footprint, \
against the clock: x points to the right, y up and z towards the viewer. Then its pins are in their holes or its feet \
on their pads again. `shape` is needed only when the footprint has several: the number from the reply of add_shape, or \
from the `shapes` that get_library_item shows with `from: \"project\"`. Without it, the last one is meant.

The reply is like that of add_shape. Look at the result with render_view. To move a shape by exact numbers, use \
edit_electronic_part with an edit of the type place_shape.

Example: turn_shape {base_revision, footprint: \"Button_Switch_THT:SW_PUSH_6mm\", about: \"z\"}";

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct FindShapes {
    board: Option<BoardId>,
    /// As get_board shows it.
    footprint: Option<String>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct TurnShape {
    /// The `revision` of the last result you read.
    base_revision: u64,
    footprint: String,
    shape: Option<usize>,
    about: Option<Axis>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct AddShape {
    /// The `revision` of the last result you read.
    base_revision: u64,
    footprint: String,
    path: Option<String>,
    similar: Option<LibraryRef>,
    #[serde(default)]
    source: String,
    #[serde(default)]
    license: String,
}

pub fn tools() -> Vec<Tool> {
    vec![
        Tool::reading("find_shapes", FIND_SHAPES, find_shapes),
        Tool::app("add_shape", ADD_SHAPE, add_shape).additive(),
        Tool::app("turn_shape", TURN_SHAPE, turn_shape),
    ]
}

/// How many similar footprints are listed for each of those on a board.
const MOST_SIMILAR: usize = 3;

fn find_shapes(view: &ProjectView<'_>, arguments: FindShapes) -> Outcome {
    let project = &view.snapshot().project;
    let mut reply = match (arguments.board, arguments.footprint) {
        (Some(board), None) => {
            let missing = view.missing_shapes(board)?;
            let row = |missing: &MissingShape| -> Outcome {
                let similar: Vec<_> = missing.similar.iter().take(MOST_SIMILAR).map(similar_part).collect();
                Ok(json!({
                    "footprint": footprint_name(project, missing.footprint)?,
                    "components": missing.components.iter().map(component_name).collect::<Vec<_>>(),
                    "reason": missing.reason,
                    "stands_in": missing.stands_in,
                    "similar": similar,
                    "more_similar": missing.similar.len().saturating_sub(MOST_SIMILAR),
                }))
            };
            pages::first_of(&missing.iter().map(row).collect::<Outcome<Vec<_>>>()?)?
        }
        (None, Some(footprint)) => {
            let footprint = footprint_called(project, &footprint)?.id;
            let similar = view.similar_shapes(&[footprint])?.remove(&footprint).unwrap_or_default();
            let with_height = |part: &SimilarPart| {
                let mut shown = similar_part(part);
                // One that cannot be read says so when it is used.
                shown["height"] = json!(view.similar_height(footprint, &part.name).ok());
                shown
            };
            json!({ "similar": similar.iter().map(with_height).collect::<Vec<_>>() })
        }
        _ => return Err(errors::invalid("give either `board` or `footprint`")),
    };
    reply["revision"] = json!(view.revision());
    Ok(reply)
}

fn similar_part(part: &SimilarPart) -> Value {
    json!({ "name": part.name, "same_body": part.has_same_body, "same_kind": part.is_same_kind })
}

fn add_shape(tools: &AgentTools, arguments: AddShape) -> Outcome<ToolOutput> {
    let AddShape { base_revision, footprint, path, similar, source, license } = arguments;
    let session = tools.session();
    let footprint = footprint_called(&session.snapshot().project, &footprint)?.id;
    let path = match (path, similar) {
        (Some(path), None) => path,
        (None, Some(like)) => {
            let (base_revision, footprints) = (Some(base_revision), vec![footprint]);
            let request = SimilarRequest { actor: Actor::Agent, base_revision, footprints, like: Some(like) };
            let outcome = session.use_similar(request)?;
            let snapshot = session.snapshot();
            let more = vec![("used_by", pages::first_of(&users_of(&snapshot.project, footprint))?)];
            return Ok(ToolOutput::Json { value: changes::describe(&snapshot, &outcome, more)? });
        }
        _ => return Err(errors::invalid("give either `path` or `similar`")),
    };
    let request = ShapeRequest {
        actor: Actor::Agent,
        base_revision: Some(base_revision),
        footprint,
        path: PathBuf::from(path),
        source,
        license,
    };
    describe(tools, footprint, session.add_shape(request)?)
}

fn turn_shape(tools: &AgentTools, arguments: TurnShape) -> Outcome<ToolOutput> {
    let TurnShape { base_revision, footprint, shape, about } = arguments;
    let session = tools.session();
    let (footprint, last) = {
        let project = &session.snapshot().project;
        let footprint = footprint_called(project, &footprint)?;
        (footprint.id, footprint.models.len().checked_sub(1))
    };
    let index = shape.or(last).ok_or_else(|| errors::error("NOT_FOUND", "the footprint has no 3D shape"))?;
    let request = ShapeTurn { actor: Actor::Agent, base_revision: Some(base_revision), footprint, index, about };
    describe(tools, footprint, session.turn_shape(request)?)
}

fn describe(tools: &AgentTools, footprint: FootprintId, placed: PlacedShape) -> Outcome<ToolOutput> {
    let snapshot = tools.session().snapshot();
    let mut places = placed.places.into_iter();
    let more = vec![
        ("shape", json!(placed.index)),
        ("place", json!(places.next())),
        ("other_places", json!(places.collect::<Vec<ShapePlace>>())),
        ("used_by", pages::first_of(&users_of(&snapshot.project, footprint))?),
    ];
    Ok(ToolOutput::Json { value: changes::describe(&snapshot, &placed.outcome, more)? })
}
