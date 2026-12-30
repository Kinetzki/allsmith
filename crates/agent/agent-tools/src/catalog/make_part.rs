//! Whole parts at once.

use allsmith_doc_model::{Command, PartId};
use allsmith_session::{MadePart, StandardKind};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{
    changes,
    tool::{Outcome, Tool},
    workspace::Workspace,
};

const MAKE_PART: &str = "\
Makes a whole part at once and returns its id as `part`, and its `name`.
- copy: the same as a part that is there, with its look and formulas, to go on with. Its features and sketches have ids \
of their own, so read it with get_model first. Assemblies and drawings keep showing the original.
- standard: a metric screw, nut, washer, insert or standoff, made of ordinary features and called like \
`Cap screw M3 × 10 (ISO 4762)`. If the project has the same one already, you get that one, with `is_new` false. Its axis \
is z, and its origin lies where it touches what it is put on: a shank goes down from there, a head stands above it. The \
top of a countersunk screw or an insert is level with the origin. Threads are smooth.

Examples:
make_part {base_revision, what: {type: \"copy\", part: \"<uuid>\"}}
make_part {base_revision, what: {type: \"standard\", kind: \"cap_screw\", size: \"M3\", length: 10}}";

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct MakePart {
    /// The `revision` of the last result you read.
    base_revision: u64,
    what: Wanted,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum Wanted {
    Copy {
        part: PartId,
        /// `Lid copy`, for a part called Lid, when left out.
        #[serde(default)]
        name: String,
    },
    Standard {
        kind: StandardKind,
        /// M1.6, M2, M2.5, M3, M4, M5, M6, M8 or M10.
        size: String,
        /// Of a screw below its head, of a countersunk one as a whole, or of a standoff. In mm.
        length: Option<f64>,
    },
}

pub fn tools() -> Vec<Tool> {
    vec![Tool::design("make_part", MAKE_PART, make_part).additive()]
}

fn make_part(workspace: &mut dyn Workspace, arguments: MakePart) -> Outcome {
    let MakePart { base_revision, what } = arguments;
    let (outcome, id, is_new) = match what {
        Wanted::Copy { part, name } => {
            let id = PartId::new();
            (workspace.apply(base_revision, vec![Command::DuplicatePart { part, id, name }])?, id, true)
        }
        Wanted::Standard { kind, size, length } => {
            let MadePart { outcome, part, is_new } = workspace.add_standard_part(base_revision, kind, &size, length)?;
            (outcome, part, is_new)
        }
    };
    let snapshot = workspace.view().snapshot();
    let name = snapshot.project.part(id).map(|part| &part.name);
    let more = vec![("part", json!(id)), ("name", json!(name)), ("is_new", json!(is_new))];
    changes::describe(&snapshot, &outcome, more)
}
