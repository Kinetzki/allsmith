//! Named numbers, which formulas use.

use allsmith_doc_model::{Command, NumberEdit, Project};
use allsmith_session::Snapshot;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::{
    changes, pages,
    tool::{Outcome, Tool},
    workspace::Workspace,
};

const EDIT_NUMBERS: &str = "\
Adds, changes, renames and deletes named numbers of the project by a list of `edits`, applied in order as one change. \
Everything that follows a number changes with it, in every part.

A step follows numbers when add_feature or edit_feature gets `formulas`, a sketch when a constraint has a `formula`. \
So first add the numbers, then use them: with the number `wall`, a step can have {formulas: {\"thickness\": \"wall\"}}.

Formulas know + - * / ^ and parentheses, min, max, abs, sqrt, sin, cos, tan, asin, acos, atan, round, floor, ceil and \
pi, with angles in degrees. A number without a unit is in mm or degrees, also when the project shows inches. The units \
mm, cm, m, in, mil and deg follow a number: 1/2 in. A formula may use other numbers, but not in a circle.

`numbers` in the reply holds what has another result or formula now, and `followed` the steps that have another number. \
If one of these cannot be built with it, the whole change is refused. Steps after them that no longer work are kept and \
listed under `problems`. get_model lists all numbers.

Example: edit_numbers {base_revision: 12, edits: [{type: \"set\", name: \"wall\", formula: \"2\"}, {type: \"set\", \
name: \"lid\", formula: \"2 * wall + 0.3\"}]}";

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct EditNumbers {
    /// The `revision` of the last result you read.
    base_revision: u64,
    edits: Vec<NumberEdit>,
}

pub fn tools() -> Vec<Tool> {
    vec![Tool::design("edit_numbers", EDIT_NUMBERS, edit_numbers)]
}

fn edit_numbers(workspace: &mut dyn Workspace, arguments: EditNumbers) -> Outcome {
    let EditNumbers { base_revision, edits } = arguments;
    let before = workspace.view().snapshot();
    let mut reply = changes::apply(workspace, base_revision, vec![Command::EditNumbers { edits }], |after| {
        vec![("numbers", json!(changed_numbers(&before.project, &after.project)))]
    })?;
    let after = workspace.view().snapshot();
    reply["followed"] = pages::first_of(&followed(&before, &after))?;
    Ok(reply)
}

/// What each number gives that has another result, formula or name now.
fn changed_numbers(before: &Project, after: &Project) -> Map<String, Value> {
    let is_new = after.numbers.iter().filter(|number| !before.numbers.contains(number));
    is_new.map(|number| (number.name.clone(), json!(number.value))).collect()
}

fn followed(before: &Snapshot, after: &Snapshot) -> Vec<Value> {
    let parts = before.project.parts.iter().zip(&after.project.parts);
    let steps = parts.flat_map(|(old, new)| {
        let steps = old.features.iter().zip(&new.features).filter(|(old, new)| !old.builds_like(new));
        steps.map(move |(_, step)| {
            json!({ "part": new.id, "part_name": new.name, "feature": step.id, "feature_name": step.name })
        })
    });
    steps.collect()
}
