//! Shapes and changes in a sketch that would take many edits one by one (D146, D147).

use allsmith_doc_model::{FeatureId, PartId, ShapeRef, SketchConstraint};
use allsmith_session::{SketchTool, Sketched, TakenEdges};
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize, de::Error};
use serde_json::Value;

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
bevelled corner, trimming, an outline beside another one, a mirrored copy, edges of the body. `tool` says what, with the \
ids of points and curves from get_model, add_sketch or an earlier reply. Everything built on the sketch follows.

What it draws carries constraints, so that it holds its shape: a rounded corner stays tangent, a mirrored copy follows \
its original. The reply lists new points and curves under `made`, and under `sizes` the new constraints with a number. \
To change a size later, use edit_sketch with set_constraint_value. `dropped` lists constraints that had to go with what \
they were about. `under_constrained` lists what can still move.

take_edges draws curves on edges of the body as it is before the sketch. They stay on their edges whatever the body \
does, until edit_sketch lets them go with let_go. A face gives all its edges. `left_out` names edges that cannot be \
taken, and why.

A corner that was rounded or bevelled keeps its old point as construction, so that distances measured to it hold. What \
does not fit is refused, and the message names the largest size that does.

Several corners take one call each, or one run_script with a loop, which is a single undo step.

A slot 30 long between its centres and 8 wide:
{base_revision, part, sketch, tool: {type: \"slot\", from: [10, 10], to: [40, 10], width: 8}}
Round a corner:
{base_revision, part, sketch, tool: {type: \"round_corner\", point: \"<uuid>\", radius: 5}}
A wall 2 thick from an open chain of lines:
{base_revision, part, sketch, tool: {type: \"offset\", curves: [\"<uuid>\", \"<uuid>\"], distance: 2, closed: true}}
The outline of a face:
{base_revision, part, sketch, tool: {type: \"take_edges\", shapes: [<reference of a face>]}}";

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct UseSketchTool {
    /// The `revision` of the last result you read.
    base_revision: u64,
    part: PartId,
    sketch: FeatureId,
    tool: SketchWork,
}

#[derive(Serialize, JsonSchema)]
#[serde(untagged)]
enum SketchWork {
    Draw(SketchTool),
    FromBody(FromBody),
}

/// Something that a sketch gets from the body.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum FromBody {
    /// Draws curves that follow edges of the body.
    TakeEdges {
        /// References from get_topology: edges, or faces for all of their edges.
        shapes: Vec<ShapeRef>,
        /// Draws lines that only help to place something.
        #[serde(default)]
        construction: bool,
    },
}

/// `type` decides first, so that a mistake is explained for the tool that was meant.
impl<'de> Deserialize<'de> for SketchWork {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let given = Value::deserialize(deserializer)?;
        if given["type"] == "take_edges" {
            return serde_json::from_value(given).map(Self::FromBody).map_err(D::Error::custom);
        }
        serde_json::from_value(given).map(Self::Draw).map_err(|error| {
            let text = error.to_string();
            let others = if text.starts_with("unknown variant") { ", `take_edges`" } else { "" };
            D::Error::custom(format!("{text}{others}"))
        })
    }
}

pub fn tools() -> Vec<Tool> {
    vec![Tool::design("use_sketch_tool", USE_SKETCH_TOOL, use_sketch_tool)]
}

fn use_sketch_tool(workspace: &mut dyn Workspace, arguments: UseSketchTool) -> Outcome {
    let UseSketchTool { base_revision, part, sketch, tool } = arguments;
    let (outcome, made, mut more) = match tool {
        SketchWork::Draw(tool) => {
            let drawn = workspace.use_sketch_tool(base_revision, part, sketch, tool)?;
            let Sketched { outcome, made, rules, dropped } = drawn;
            let sizes: Vec<SketchConstraint> = rules.into_iter().filter(|rule| rule.rule.number().is_some()).collect();
            (outcome, made, vec![("sizes", pages::first_of(&sizes)?), ("dropped", pages::first_if_any(&dropped)?)])
        }
        SketchWork::FromBody(FromBody::TakeEdges { shapes, construction }) => {
            let TakenEdges { outcome, made, left_out } =
                workspace.take_edges(base_revision, part, sketch, &shapes, construction)?;
            (outcome, made, vec![("left_out", pages::first_if_any(&left_out)?)])
        }
    };
    let snapshot = workspace.view().snapshot();
    more.push(("made", pages::first_of(&made)?));
    more.push(("under_constrained", under_constrained(&snapshot, part, sketch, &Labels::default())));
    changes::describe(&snapshot, &outcome, more)
}
