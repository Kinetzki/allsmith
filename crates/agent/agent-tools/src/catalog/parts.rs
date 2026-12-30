//! Solid features of a part.

use allsmith_doc_model::{Command, Feature, FeatureId, FeatureKind, Formulas, PartId};
use allsmith_session::{FeatureStatus, Snapshot};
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
Changes a feature or its place, all in one step.
- `kind` replaces all its parameters: send them complete as get_model shows them, with your changes. The type cannot \
change.
- `off` true keeps it without building it, to compare or to look for a mistake. What needs it is off with it, listed as \
`also_off`, and is no problem. `off` false brings all of that back. Sketches can be switched off, too.
- `before` moves it in the build order, but not across a feature that it needs or that needs it.

Everything after the feature is rebuilt. If the feature itself cannot be built with the new values or at the new place, \
the edit is refused. Later features that no longer work are kept and listed under `problems`: repair them or call undo. \
Use edit_sketch for what is in a sketch and rename_item for names.

Example: edit_feature {base_revision, part: \"<uuid>\", feature: \"<uuid>\", off: true}";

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
    kind: Option<FeatureKind>,
    /// All formulas of the feature from now on, as in add_feature. When left out, each one stays whose number you send
    /// unchanged, and a new number ends it.
    formulas: Option<Formulas>,
    off: Option<bool>,
    /// The feature that comes right after it then, or `end`.
    before: Option<Place>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
#[serde(expecting = "expected the id of a feature, or \"end\"")]
enum Place {
    End(End),
    Before(FeatureId),
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum End {
    End,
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
    let feature = Feature { id, name, formulas, ..Feature::new(kind) };
    let command = Command::AddFeature { part, feature, after };
    changes::apply(workspace, base_revision, vec![command], |snapshot| {
        let made = [("feature", json!(id)), ("bodies", json!(bodies_of(snapshot, part, id)))];
        made.into_iter().chain(switched_off(snapshot, part, id)).collect()
    })
}

fn edit_feature(workspace: &mut dyn Workspace, arguments: EditFeature) -> Outcome {
    let EditFeature { base_revision, part, feature, kind, formulas, off, before } = arguments;
    if formulas.is_some() && kind.is_none() {
        return Err(errors::invalid("formulas: send them together with `kind`"));
    }
    kind.iter().try_for_each(refuse_others)?;
    // First, so that new parameters of a feature that comes back are refused if they do not work.
    let switch = off.map(|off| Command::SwitchFeature { part, feature, off });
    let edit = kind.map(|kind| Command::EditFeature { part, feature, kind, formulas });
    let to = before.map(|place| match place {
        Place::End(End::End) => None,
        Place::Before(other) => Some(other),
    });
    let mv = to.map(|before| Command::MoveFeature { part, feature, before });
    let commands: Vec<_> = [switch, edit, mv].into_iter().flatten().collect();
    if commands.is_empty() {
        return Err(errors::invalid("say what to change: `kind`, `off` or `before`"));
    }
    changes::apply(workspace, base_revision, commands, |snapshot| {
        let bodies = ("bodies", json!(bodies_of(snapshot, part, feature)));
        std::iter::once(bodies).chain(switched_off(snapshot, part, feature)).collect()
    })
}

/// Because of what a feature is off, or what is off because of it.
fn switched_off(snapshot: &Snapshot, part: PartId, feature: FeatureId) -> Option<(&'static str, Value)> {
    let because_of = |id: FeatureId| match snapshot.parts.get(&part)?.features.get(&id)? {
        FeatureStatus::Off { because_of } => Some(*because_of),
        _ => None,
    };
    let other = because_of(feature)?;
    if other != feature {
        return Some(("off_because_of", json!(other)));
    }
    let steps = snapshot.project.part(part)?.features.iter();
    let also = steps.filter(|step| step.id != feature && because_of(step.id) == Some(feature));
    Some(("also_off", also.map(|step| json!({ "feature": step.id, "name": step.name })).collect()))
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
