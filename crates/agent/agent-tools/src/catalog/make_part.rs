//! Whole parts at once.

use allsmith_doc_model::{Command, PartId};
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

Example: make_part {base_revision, what: {type: \"copy\", part: \"<uuid>\"}}";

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
}

pub fn tools() -> Vec<Tool> {
    vec![Tool::design("make_part", MAKE_PART, make_part).additive()]
}

fn make_part(workspace: &mut dyn Workspace, arguments: MakePart) -> Outcome {
    let MakePart { base_revision, what } = arguments;
    let id = PartId::new();
    let command = match what {
        Wanted::Copy { part, name } => Command::DuplicatePart { part, id, name },
    };
    changes::apply(workspace, base_revision, vec![command], |snapshot| {
        let name = snapshot.project.part(id).map(|part| &part.name);
        vec![("part", json!(id)), ("name", json!(name))]
    })
}
