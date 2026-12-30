use allsmith_doc_model::{Command, Dimension, DimensionId, DrawingId, DrawingView, Sheet, TitleBlock, ViewId};
use allsmith_session::ProjectView;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{
    changes::{self, to_json},
    labels::{self, Labels},
    schema,
    tool::{Outcome, Tool},
    workspace::Workspace,
};

const EDIT_DRAWING: &str = "\
Changes a 2D drawing by a list of `edits`, applied in order as one change. Sheet positions are millimetres from the \
lower left corner of the paper.

Views: start with a `base` view of a part or assembly. `projected` views sit on one `side` of their `parent` and stay \
lined up with it, so only the free coordinate of their `position` counts. They move along when the parent is moved. A \
`section` view cuts the model of its parent with the plane through `origin` with `normal`, both in model coordinates, \
and looks against the normal. A parent that sees the plane edge-on shows the cutting line, marked A for a section named \
\"Section A-A\". With `exploded`, from 0 to 1, a base view and those that come from it show an assembly pulled apart, \
without distances between its parts. The scale is set for the whole sheet: 0.5 means 1:2.

Dimensions show real sizes at every scale. In all views but an isometric one, `linear` leaves out the part that lies \
along the viewing direction. `linear` with only `a` gives the length of an edge, with `b` the distance between two \
shapes. `radial`, `diameter` and `hole` take a round edge. Shapes are references from get_topology. When the view \
shows an assembly, name the `instance` too. `text_at` is relative to the centre of the view.

New views and dimensions may get a short label as `id` that other edits in the same call can use. `ids` in the reply \
holds their UUIDs. get_drawing shows the measured values, export_file writes PDF or DXF.

Front view of a part with one dimension, and the view from above:
edits: [{type: \"add_view\", view: {id: \"front\", position: [120, 200], kind: {type: \"base\", model: {type: \"part\", \
id: \"<uuid>\"}, direction: \"front\"}}}, {type: \"add_view\", view: {position: [120, 100], kind: {type: \"projected\", \
parent: \"front\", side: \"below\"}}}, {type: \"add_dimension\", dimension: {view: \"front\", kind: {type: \"linear\", \
a: {shape: <reference of an edge>}}, text_at: [0, -30]}}]";

const GET_DRAWING: &str = "\
Draws all views of a drawing and reports, for each view, whether it worked and the `value` and `text` of its \
dimensions. A dimension without a value is `dangling`, and its `reason` says why, such as a deleted shape or a view \
that does not show the distance. Give it another reference or another `view` with edit_dimension, or delete it.";

/// Fields of views, dimensions and edits that name a view or dimension.
const LINKS: [&str; 3] = ["view", "parent", "dimension"];

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum DrawingEdit {
    /// Paper size, scale and projection. Standard sizes: A4 297 x 210, A3 420 x 297, A2 594 x 420.
    SetSheet {
        sheet: Sheet,
    },
    /// Replaces all fields. Fields left out become empty.
    SetTitleBlock {
        title_block: TitleBlock,
    },
    AddView {
        view: DrawingView,
    },
    /// Replaces the view that has the same id. The views projected from it move along with it.
    EditView {
        view: DrawingView,
    },
    /// Also removes the view's dimensions and the views that come from it.
    DeleteView {
        view: ViewId,
    },
    AddDimension {
        dimension: Dimension,
    },
    /// Replaces the dimension that has the same id.
    EditDimension {
        dimension: Dimension,
    },
    DeleteDimension {
        dimension: DimensionId,
    },
}

impl DrawingEdit {
    fn command(self, drawing: DrawingId) -> Command {
        match self {
            Self::SetSheet { sheet } => Command::SetSheet { drawing, sheet },
            Self::SetTitleBlock { title_block } => Command::SetTitleBlock { drawing, title_block },
            Self::AddView { view } => Command::AddView { drawing, view },
            Self::EditView { view } => Command::EditView { drawing, view },
            Self::DeleteView { view } => Command::DeleteView { drawing, view },
            Self::AddDimension { dimension } => Command::AddDimension { drawing, dimension },
            Self::EditDimension { dimension } => Command::EditDimension { drawing, dimension },
            Self::DeleteDimension { dimension } => Command::DeleteDimension { drawing, dimension },
        }
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct EditDrawing {
    /// The `revision` of the last result you read.
    base_revision: u64,
    drawing: DrawingId,
    edits: Vec<DrawingEdit>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct GetDrawing {
    drawing: DrawingId,
}

pub fn tools() -> Vec<Tool> {
    let with_labels = |schema: &mut Value| schema::allow_labels(schema, &LINKS);
    vec![
        Tool::prepared("edit_drawing", EDIT_DRAWING, |arguments| labels::resolve(arguments, &LINKS), edit_drawing)
            .with_schema(with_labels),
        Tool::reading("get_drawing", GET_DRAWING, get_drawing),
    ]
}

fn edit_drawing(workspace: &mut dyn Workspace, arguments: EditDrawing, labels: Labels) -> Outcome {
    let EditDrawing { base_revision, drawing, edits } = arguments;
    let commands = edits.into_iter().map(|edit| edit.command(drawing)).collect();
    changes::apply_edits(workspace, base_revision, commands, &labels)
}

fn get_drawing(view: &ProjectView<'_>, arguments: GetDrawing) -> Outcome {
    let mut rendered = to_json(&view.render_drawing(arguments.drawing)?)?;
    rendered["revision"] = json!(view.revision());
    drop_lines(&mut rendered);
    Ok(rendered)
}

/// The drawn lines and the places of the parts are many and tell an agent nothing. An exported PDF shows them.
fn drop_lines(rendered: &mut Value) {
    const DRAWN: [&str; 10] =
        ["visible", "hidden", "smooth", "cut_faces", "hatch", "lines", "arrows", "rows", "cutting_lines", "placements"];
    match rendered {
        Value::Object(fields) => {
            fields.retain(|name, _| !DRAWN.contains(&name.as_str()));
            fields.values_mut().for_each(drop_lines);
        }
        Value::Array(items) => items.iter_mut().for_each(drop_lines),
        _ => {}
    }
}
