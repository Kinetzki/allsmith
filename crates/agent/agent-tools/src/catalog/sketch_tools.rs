//! Shapes and changes in a sketch that would take many edits one by one (D146).

use allsmith_doc_model::{FeatureId, PartId, SketchConstraint};
use allsmith_session::{SketchTool, Sketched};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::sketches::under_constrained;
use crate::{
    changes,
    labels::Labels,
    pages,
    tool::{Outcome, Tool},
    workspace::Workspace,
};

const USE_SKETCH_TOOL: &str = "\
Draws or changes something in a sketch that would take many edits, as one change: a slot, a polygon, a rounded or \
bevelled corner, trimming, an outline beside another one, a mirrored copy. `tool` says what, with the ids of points and \
curves from get_model, add_sketch or an earlier reply. Everything built on the sketch follows.

What it draws carries constraints, so that it holds its shape: a rounded corner stays tangent, an offset outline and a \
mirrored copy follow their original. The reply lists new points and curves under `made`, and under `sizes` the new \
constraints with a number. To change a size later, use edit_sketch with set_constraint_value on one of these. \
`dropped` lists constraints that had to go, because what they were about is gone. `under_constrained` lists what can \
still move.

A corner that was rounded or bevelled keeps its old point as construction, so that distances measured to it hold. What \
does not fit is refused, and the message names the largest size that does.

Several corners take one call each, or one run_script with a loop, which is a single undo step.

A slot 30 long between its centres and 8 wide:
{base_revision, part, sketch, tool: {type: \"slot\", from: [10, 10], to: [40, 10], width: 8}}
Round a corner:
{base_revision, part, sketch, tool: {type: \"round_corner\", point: \"<uuid>\", radius: 5}}
A wall 2 thick from an open chain of lines:
{base_revision, part, sketch, tool: {type: \"offset\", curves: [\"<uuid>\", \"<uuid>\"], distance: 2, closed: true}}";

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct UseSketchTool {
    /// The `revision` of the last result you read.
    base_revision: u64,
    part: PartId,
    sketch: FeatureId,
    tool: SketchTool,
}

pub fn tools() -> Vec<Tool> {
    vec![Tool::design("use_sketch_tool", USE_SKETCH_TOOL, use_sketch_tool)]
}

fn use_sketch_tool(workspace: &mut dyn Workspace, arguments: UseSketchTool) -> Outcome {
    let UseSketchTool { base_revision, part, sketch, tool } = arguments;
    let Sketched { outcome, made, rules, dropped } = workspace.use_sketch_tool(base_revision, part, sketch, tool)?;
    let sizes: Vec<SketchConstraint> = rules.into_iter().filter(|rule| rule.rule.number().is_some()).collect();
    let snapshot = workspace.view().snapshot();
    let more = vec![
        ("made", pages::first_of(&made)?),
        ("sizes", pages::first_of(&sizes)?),
        ("dropped", pages::first_if_any(&dropped)?),
        ("under_constrained", under_constrained(&snapshot, part, sketch, &Labels::default())),
    ];
    changes::describe(&snapshot, &outcome, more)
}
