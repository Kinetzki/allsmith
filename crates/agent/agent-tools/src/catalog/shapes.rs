//! 3D shapes that somebody puts on footprints.

use std::path::PathBuf;

use allsmith_session::{Actor, AddedShape, ShapeRequest};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::electronic_parts::{footprint_called, users_of};
use crate::{
    AgentTools, ToolOutput, changes, pages,
    tool::{Outcome, Tool},
};

const ADD_SHAPE: &str = "\
Puts a 3D shape on a footprint that the project uses, for instance the manufacturer's STEP file of a part that KiCad \
has no shape for. All components with this footprint show it: on the board in 3D, in assemblies, in the check for \
interference and in STEP files. Shapes that the footprint has already stay, at most 10 in all.

`footprint` as get_board shows it. `path` is a .step or .stp file inside the project folder. It is copied into the \
project. Say in `source` where the file comes from, best with the address of the page, and in `license` what its \
licence allows, so that the user knows whether it may be passed on.

allsmith sets the shape down on the footprint: pins in their holes or feet on their pads, and the outline on the drawn \
one. The reply has this `place`: its `offset` in mm, its `rotation` in degrees and its `scale`, as KiCad counts them. \
`other_places` come into question as well, the better ones first. `used_by` lists the components that show the shape.

A shape can stand turned or upside down, and allsmith cannot tell. Look at it with render_view, and ask the user to \
check it, too. When it stands wrong, take it back with undo.

Example: add_shape {base_revision, footprint: \"Button_Switch_THT:SW_PUSH_6mm\", path: \"vendor/switch.step\", source: \
\"downloaded by the user\"}";

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct AddShape {
    /// The `revision` of the last result you read.
    base_revision: u64,
    footprint: String,
    path: String,
    #[serde(default)]
    source: String,
    #[serde(default)]
    license: String,
}

pub fn tools() -> Vec<Tool> {
    vec![Tool::app("add_shape", ADD_SHAPE, add_shape).additive()]
}

fn add_shape(tools: &AgentTools, arguments: AddShape) -> Outcome<ToolOutput> {
    let AddShape { base_revision, footprint, path, source, license } = arguments;
    let session = tools.session();
    let footprint = footprint_called(&session.snapshot().project, &footprint)?.id;
    let request = ShapeRequest {
        actor: Actor::Agent,
        base_revision: Some(base_revision),
        footprint,
        path: PathBuf::from(path),
        source,
        license,
    };
    let AddedShape { outcome, places, .. } = session.add_shape(request)?;
    let snapshot = session.snapshot();
    let mut places = places.into_iter();
    let more = vec![
        ("place", json!(places.next())),
        ("other_places", json!(places.collect::<Vec<_>>())),
        ("used_by", pages::first_of(&users_of(&snapshot.project, footprint))?),
    ];
    Ok(ToolOutput::Json { value: changes::describe(&snapshot, &outcome, more)? })
}
