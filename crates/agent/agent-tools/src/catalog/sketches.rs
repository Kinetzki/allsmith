use allsmith_doc_model::{
    Command, EntityId, Feature, FeatureId, FeatureKind, Formulas, PartId, PlaneRef, Sketch, SketchConstraint,
    SketchEdit, SketchEntity,
};
use allsmith_session::Snapshot;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{
    arguments, changes, errors,
    labels::{self, Labels},
    pages, schema,
    shapes::{Outline, Shape},
    tool::{Outcome, Tool},
    workspace::Workspace,
};

const ADD_SKETCH: &str = "\
Adds a 2D sketch to a part and returns its id as `sketch`, and under `ids` the UUID behind every label.

`plane`: xy (normal +Z), xz (normal -Y) or yz (normal +X). Sketch X and Y run along the two axes in the name. Or a flat \
face from get_topology: sketch 0,0 is the `origin` of that face, X its `x_direction`, and the normal points out of the \
body. Or midway between two faces, or turned around an axis or edge. `offset` moves any plane along its normal. The \
reply says under `sketch_plane` where the sketch lies.

`shapes` draws rectangles, circles and polylines in one line each. For anything else use `entities`: points, and lines, \
arcs and circles that refer to points by id. Give new items a short label as `id` and use it in the same call. In later \
calls use the UUIDs from the reply.

Closed outlines become solid material, and an outline inside another one becomes a hole in it. Curves must meet by \
sharing a point. `construction` curves are help lines only. A point that no curve uses marks the place of a hole \
feature.

`constraints` are optional and make later changes easy. Contradicting ones are refused with SKETCH_CONFLICT. \
`under_constrained` in the reply lists what can still move, which is allowed.

Plate 40 x 20 with a round hole:
{base_revision, part, plane: {type: \"xy\"}, shapes: [{type: \"rectangle\", label: \"plate\", min: [0, 0], max: [40, \
20]}, {type: \"circle\", label: \"bore\", center: [20, 10], radius: 3}]}
Place for a drilled hole at height 10:
{base_revision, part, plane: {type: \"xy\", offset: 10}, entities: [{id: \"spot\", geometry: {type: \"point\", at: \
[20, 10]}}]}
Other planes:
{base_revision, part, plane: {type: \"face\", face: <reference of a face>, offset: 5}}
{base_revision, part, plane: {type: \"middle\", first: <reference of a face>, second: <reference of another face>}}
{base_revision, part, plane: {type: \"turned\", from: {type: \"xy\"}, around: {type: \"edge\", edge: <reference of an \
edge>}, angle: 30}}";

const EDIT_SKETCH: &str = "\
Changes a sketch by a list of `edits`, applied in order as one change. Everything built on the sketch follows.

Get the ids of entities and constraints from add_sketch's reply or from get_model. New items may get a label as `id` \
that later edits in the same call can use. `ids` in the reply holds their UUIDs.

To change a size, prefer set_constraint_value on its constraint, such as `plate.width` from add_sketch. move_point only \
moves what the constraints leave free. remove_entity also removes the curves and constraints that use the entity.

Features that no longer work with the new sketch are kept and listed under `problems`.

Examples of an edit:
{type: \"set_constraint_value\", constraint: \"<uuid>\", value: 50}
{type: \"add_constraint\", constraint: {rule: {type: \"diameter\", curve: \"<uuid>\", value: 8}}}";

/// Fields of entities, constraints and edits that name an entity or constraint.
const LINKS: [&str; 11] =
    ["start", "end", "center", "a", "b", "line", "point", "curve", "circle", "entity", "constraint"];

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct AddSketch {
    /// The `revision` of the last result you read.
    base_revision: u64,
    part: PartId,
    /// Shown in the feature tree. A name such as `Sketch 2` is made up when left out.
    #[serde(default)]
    name: String,
    plane: PlaneRef,
    /// Lets numbers of the plane follow formulas with the numbers of edit_numbers: {"sketch.plane.offset": "2 * wall"}.
    #[serde(default)]
    formulas: Formulas,
    /// Ready-made outlines, drawn before `entities`.
    #[serde(default)]
    shapes: Vec<Shape>,
    #[serde(default)]
    entities: Vec<SketchEntity>,
    #[serde(default)]
    constraints: Vec<SketchConstraint>,
    /// Inserts the sketch after this feature instead of at the end.
    after: Option<FeatureId>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct EditSketch {
    /// The `revision` of the last result you read.
    base_revision: u64,
    part: PartId,
    sketch: FeatureId,
    edits: Vec<SketchEdit>,
}

pub fn tools() -> Vec<Tool> {
    let with_labels = |schema: &mut Value| schema::allow_labels(schema, &LINKS);
    vec![
        Tool::prepared("add_sketch", ADD_SKETCH, prepare_sketch, add_sketch).with_schema(with_labels).additive(),
        Tool::prepared("edit_sketch", EDIT_SKETCH, |arguments| labels::resolve(arguments, &LINKS), edit_sketch)
            .with_schema(with_labels),
    ]
}

/// Turns the shapes into entities and constraints, and then all labels into ids.
fn prepare_sketch(arguments: &mut Value) -> Outcome<Labels> {
    if let Some(shapes) = arguments.get("shapes") {
        let Shapes { shapes } = arguments::parse(json!({ "shapes": shapes }))?;
        let mut outline = Outline::default();
        shapes.iter().try_for_each(|shape| outline.add(shape))?;
        append(arguments, "entities", outline.entities)?;
        append(arguments, "constraints", outline.constraints)?;
    }
    labels::resolve(arguments, &LINKS)
}

#[derive(Serialize, Deserialize, JsonSchema)]
struct Shapes {
    shapes: Vec<Shape>,
}

/// Behind the agent's own items, so that error messages count those as the agent does.
fn append(arguments: &mut Value, field: &str, items: Vec<Value>) -> Outcome<()> {
    let Value::Object(fields) = arguments else { return Ok(()) };
    match fields.entry(field).or_insert_with(|| json!([])) {
        Value::Array(existing) => existing.extend(items),
        _ => return Err(errors::invalid(format!("{field}: expected a list"))),
    }
    Ok(())
}

fn add_sketch(workspace: &mut dyn Workspace, arguments: AddSketch, labels: Labels) -> Outcome {
    let AddSketch { base_revision, part, name, plane, formulas, shapes: _, entities, constraints, after } = arguments;
    let id = FeatureId::new();
    let kind = FeatureKind::Sketch { sketch: Sketch { plane, entities, constraints } };
    let feature = Feature { id, name, formulas, ..Feature::new(kind) };
    let command = Command::AddFeature { part, feature, after };
    let outcome = workspace.apply(base_revision, vec![command])?;
    let snapshot = workspace.view().snapshot();
    let free = under_constrained(&snapshot, part, id, &labels)?;
    let plane = snapshot.parts.get(&part).and_then(|state| state.sketch_planes.get(&id));
    let more = vec![
        ("sketch", json!(id)),
        ("sketch_plane", json!(plane)),
        ("ids", json!(labels)),
        ("under_constrained", free),
    ];
    changes::describe(&snapshot, &outcome, more)
}

fn edit_sketch(workspace: &mut dyn Workspace, arguments: EditSketch, labels: Labels) -> Outcome {
    let EditSketch { base_revision, part, sketch, edits } = arguments;
    let outcome = workspace.apply(base_revision, vec![Command::EditSketch { part, sketch, edits }])?;
    let snapshot = workspace.view().snapshot();
    let free = under_constrained(&snapshot, part, sketch, &labels)?;
    changes::describe(&snapshot, &outcome, vec![("ids", json!(labels)), ("under_constrained", free)])
}

/// Entities that can still move, by label where this call gave them one.
pub(super) fn under_constrained(snapshot: &Snapshot, part: PartId, sketch: FeatureId, labels: &Labels) -> Outcome {
    let status = snapshot.parts.get(&part).and_then(|state| state.features.get(&sketch));
    let free: Vec<EntityId> = status
        .and_then(|status| serde_json::to_value(status).ok())
        .and_then(|mut status| serde_json::from_value(status["under_constrained"].take()).ok())
        .unwrap_or_default();
    let label = |id: &EntityId| labels.iter().find(|(_, known)| **known == id.0).map(|(label, _)| label.clone());
    let named: Vec<_> = free.iter().map(|id| label(id).unwrap_or_else(|| id.to_string())).collect();
    pages::whole_or_first_of(&named)
}
