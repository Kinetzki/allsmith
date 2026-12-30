//! Solid features of a part.

use allsmith_doc_model::{Command, Feature, FeatureId, FeatureKind, Formulas, PartId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{
    changes::{self, bodies_of},
    errors, schema,
    tool::{Outcome, Tool},
    workspace::Workspace,
};

const ADD_FEATURE: &str = "\
Adds a solid feature to a part and returns its id as `feature` and the bodies it created as `bodies`. `kind.type` \
selects it:
- extrude: pushes the closed outlines of `sketch` by `distance` along the sketch normal. `direction` reverse goes the \
other way, symmetric goes half to each side.
- revolve: turns the outlines about `axis` by `angle` degrees. The outline must not cross the axis.
- sweep: moves the outline of `profile` along the curves of the sketch `path`. An open path needs an end on the plane \
of `profile`, a closed one has to cross it.
- loft: connects two or more sketches.
- hole: drills at every free-standing point of `sketch` (a point no curve uses) against the sketch normal. So put the \
sketch on the face where the drill enters, or on an xy plane with `offset` at the height of the top.
- fillet and chamfer take `edges`, shell takes `openings` (faces to remove): references from get_topology.
- linear_pattern, circular_pattern and mirror repeat an extrude, revolve, sweep, loft or hole feature `source`. \
`count` includes the original.
- boolean combines whole bodies.

`operation` of extrude, revolve, sweep and loft: new_body (default), or join, cut, intersect with an existing body. \
Without `target` that is the body created last. To cut a pocket, sketch on the face and extrude with direction \
reverse and operation {type: \"cut\"}.

A feature that cannot be built is refused with BUILD_FAILED. Use add_sketch for sketches and import_step for STEP files.

Examples of `kind`:
{type: \"extrude\", sketch: \"<uuid>\", distance: 10, operation: {type: \"join\"}}
{type: \"hole\", sketch: \"<uuid>\", diameter: 6, depth: {type: \"blind\", depth: 8}}
{type: \"fillet\", edges: [<reference of an edge>], radius: 2}";

const EDIT_FEATURE: &str = "\
Replaces all parameters of a feature. Send the complete `kind` as get_model shows it, with your changes. The type \
cannot change. Everything after the feature is rebuilt.

If the feature itself cannot be built with the new values, the edit is refused. Later features that no longer work are \
kept and listed under `problems`: repair them or call undo. Use edit_sketch for sketches and rename_item for names.";

const DELETE_FEATURE: &str = "\
Deletes a feature or sketch. Features that depend on it are kept, fail, and are listed under `problems`.";

/// These kinds have tools of their own.
const NOT_HERE: [&str; 2] = ["sketch", "imported"];

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct AddFeature {
    /// The `revision` of the last result you read.
    base_revision: u64,
    part: PartId,
    /// Shown in the feature tree. A name such as `Extrude 2` is made up when left out.
    #[serde(default)]
    name: String,
    kind: FeatureKind,
    /// Lets numbers in `kind` follow formulas with the numbers of edit_numbers, by their place: {"distance": "2 * wall",
    /// "depth.depth": "height - 1"}. The number in that place can then be any.
    #[serde(default)]
    formulas: Formulas,
    /// Inserts the feature after this one instead of at the end.
    after: Option<FeatureId>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct EditFeature {
    /// The `revision` of the last result you read.
    base_revision: u64,
    part: PartId,
    feature: FeatureId,
    kind: FeatureKind,
    /// All formulas of the feature from now on, as in add_feature. When left out, each one stays whose number you send
    /// unchanged, and a new number ends it.
    formulas: Option<Formulas>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct DeleteFeature {
    /// The `revision` of the last result you read.
    base_revision: u64,
    part: PartId,
    feature: FeatureId,
}

pub fn tools() -> Vec<Tool> {
    let without_others = |schema: &mut Value| schema::remove_variants(schema, "FeatureKind", &NOT_HERE);
    vec![
        Tool::design("add_feature", ADD_FEATURE, add_feature).with_schema(without_others).additive(),
        Tool::design("edit_feature", EDIT_FEATURE, edit_feature).with_schema(without_others),
        Tool::design("delete_feature", DELETE_FEATURE, delete_feature),
    ]
}

fn add_feature(workspace: &mut dyn Workspace, arguments: AddFeature) -> Outcome {
    let AddFeature { base_revision, part, name, kind, formulas, after } = arguments;
    refuse_others(&kind)?;
    let id = FeatureId::new();
    let command = Command::AddFeature { part, feature: Feature { id, name, kind, formulas }, after };
    changes::apply(workspace, base_revision, vec![command], |snapshot| {
        vec![("feature", json!(id)), ("bodies", json!(bodies_of(snapshot, part, id)))]
    })
}

fn edit_feature(workspace: &mut dyn Workspace, arguments: EditFeature) -> Outcome {
    let EditFeature { base_revision, part, feature, kind, formulas } = arguments;
    refuse_others(&kind)?;
    let command = Command::EditFeature { part, feature, kind, formulas };
    changes::apply(workspace, base_revision, vec![command], |snapshot| {
        vec![("bodies", json!(bodies_of(snapshot, part, feature)))]
    })
}

fn delete_feature(workspace: &mut dyn Workspace, arguments: DeleteFeature) -> Outcome {
    let DeleteFeature { base_revision, part, feature } = arguments;
    changes::apply(workspace, base_revision, vec![Command::DeleteFeature { part, feature }], |_| Vec::new())
}

fn refuse_others(kind: &FeatureKind) -> Outcome<()> {
    match kind {
        FeatureKind::Sketch { .. } => Err(errors::invalid("kind: use add_sketch and edit_sketch for sketches")),
        FeatureKind::Imported { .. } => Err(errors::invalid("kind: use import_step for STEP files")),
        _ => Ok(()),
    }
}
