//! Shapes and changes in a sketch that would take many edits one by one (D146, D147, A768).

use allsmith_doc_model::{FeatureId, PartId, ShapeRef, SketchConstraint};
use allsmith_session::{DxfDrawing, DxfInsertion, InsertedDxf, SketchTool, Sketched, TakenEdges};
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize, de::Error};
use serde_json::{Value, json};

use super::{sketches::under_constrained, topology};
use crate::{
    changes,
    labels::Labels,
    pages,
    tool::{Outcome, Tool},
    workspace::Workspace,
};

const USE_SKETCH_TOOL: &str = "\
Does in one change what would take many edits in a sketch: a slot, a polygon, a rounded or bevelled corner, \
trimming, an outline beside another one, a mirrored copy, edges of the body, a DXF file. `tool` says what, with the \
ids of points and curves from get_model, add_sketch or an earlier reply.

What it draws carries constraints that hold its shape: a rounded corner stays tangent, a mirrored copy follows its \
original. The reply lists new points and curves under `made`, and under `sizes` the new constraints with a number, \
which edit_sketch changes with set_constraint_value. `dropped` lists constraints that went with their curves. \
`under_constrained` lists what can still move.

take_edges draws curves on edges that the body has before the sketch. They follow their edges until edit_sketch lets \
them go with let_go. A face gives all its edges. `left_out` names edges that cannot be taken, and why.

insert_dxf draws a DXF file of the project folder, without constraints. Compare `size` with what it should be: a file \
that names no unit counts as mm. If that is wrong, undo and give `unit`. `center` says where the middle goes.

A rounded or bevelled corner keeps its old point as construction, so that distances to it hold. What does not fit is \
refused, with the largest size that does. Several corners: a loop in run_script, as one undo step.

A slot 30 long between its centres and 8 wide:
{base_revision, part, sketch, tool: {type: \"slot\", from: [10, 10], to: [40, 10], width: 8}}
Round a corner:
{base_revision, part, sketch, tool: {type: \"round_corner\", point: \"<uuid>\", radius: 5}}
A wall 2 thick from an open chain of lines:
{base_revision, part, sketch, tool: {type: \"offset\", curves: [\"<uuid>\", \"<uuid>\"], distance: 2, closed: true}}
The outline of a face:
{base_revision, part, sketch, tool: {type: \"take_edges\", shapes: [<reference of a face>]}}
A file in inches:
{base_revision, part, sketch, tool: {type: \"insert_dxf\", path: \"in/plate.dxf\", unit: \"in\", center: [0, 0]}}";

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
    FromFile(FromFile),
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

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
enum FromFile {
    /// Draws the lines, arcs and circles of a DXF file.
    InsertDxf(DxfInsertion),
}

/// `type` decides first, so that a mistake is explained for the tool that was meant.
impl<'de> Deserialize<'de> for SketchWork {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let given = Value::deserialize(deserializer)?;
        if given["type"] == "take_edges" {
            return serde_json::from_value(given).map(Self::FromBody).map_err(D::Error::custom);
        }
        if given["type"] == "insert_dxf" {
            return serde_json::from_value(given).map(Self::FromFile).map_err(D::Error::custom);
        }
        serde_json::from_value(given).map(Self::Draw).map_err(|error| {
            let text = error.to_string();
            let others = if text.starts_with("unknown variant") { ", `take_edges`, `insert_dxf`" } else { "" };
            D::Error::custom(format!("{text}{others}"))
        })
    }
}

pub fn tools() -> Vec<Tool> {
    vec![Tool::design("use_sketch_tool", USE_SKETCH_TOOL, use_sketch_tool)]
}

fn use_sketch_tool(workspace: &mut dyn Workspace, arguments: UseSketchTool) -> Outcome {
    let UseSketchTool { base_revision, part, sketch, tool } = arguments;
    let is_held = !matches!(tool, SketchWork::FromFile(_));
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
        SketchWork::FromFile(FromFile::InsertDxf(insertion)) => {
            let InsertedDxf { outcome, drawing } = workspace.insert_dxf(base_revision, part, sketch, &insertion)?;
            let figures = figures(&drawing);
            (outcome, drawing.entities, figures)
        }
    };
    let snapshot = workspace.view().snapshot();
    more.push(("made", pages::first_of(&made)?));
    if is_held {
        more.push(("under_constrained", under_constrained(&snapshot, part, sketch, &Labels::default())?));
    }
    changes::describe(&snapshot, &outcome, more)
}

fn figures(drawing: &DxfDrawing) -> Vec<(&'static str, Value)> {
    let DxfDrawing { corners: [low, high], unit, names_unit, joined, left_out, .. } = drawing;
    let mut size = json!([high[0] - low[0], high[1] - low[1]]);
    topology::round(&mut size, 6);
    vec![
        ("size", size),
        ("corners", json!([low, high])),
        ("unit", json!(unit)),
        ("file_names_unit", json!(names_unit)),
        ("closed_gaps", json!(joined)),
        ("left_out", json!(left_out)),
    ]
}
