//! Solid features of a part.

use allsmith_doc_model::{Command, Feature, FeatureId, FeatureKind, Formulas, PartId};
use allsmith_fasteners::ScrewHole;
use allsmith_session::{FeatureStatus, Snapshot};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{
    catalog::screws::Screw,
    changes::{self, bodies_of},
    errors, schema,
    tool::{Outcome, Tool},
    workspace::Workspace,
};

const ADD_FEATURE: &str = "\
Adds a solid feature to a part. Returns its id as `feature` and new bodies as `bodies`. `kind.type` selects it:
- extrude: pushes the closed outlines of `sketch` along its normal, by `distance` or `until` a flat face or through \
all. `direction` reverse goes the other way, symmetric half of it each way.
- revolve: turns the outlines about `axis`, which must not cross them, by `angle` degrees.
- sweep: moves the outline of `profile` along the sketch `path`. An open path needs an end on the plane of `profile`, \
a closed one crosses it.
- loft: connects two or more sketches.
- hole: drills at every point of `sketch` that no curve uses, against its normal. So put the sketch on the face where \
it enters, or on xy with `offset` at the height of the top. `screw` knows its numbers.
- text: a line of letters, engraved in the face of its `plane` with operation cut or raised on it with join.
- thread: a real one in a round `face`. Slow, so only for printing, with `play` 0.1 to 0.2. Otherwise `screw` will do.
- fillet and chamfer take `edges`, shell takes `openings` (faces to remove): references from get_topology.
- linear_pattern, circular_pattern and mirror repeat `source`, one or more of extrude, revolve, sweep, loft, hole \
and text. `count` includes the original.
- move_bodies moves, turns, mirrors or scales whole bodies, or makes `copies`. split_body cuts one along a plane. \
boolean combines several.

`operation` of all but boolean: new_body (default), or join, cut, intersect with `target` or else the body created \
last. For a pocket, sketch on the face and cut in direction reverse.

Use add_sketch for sketches and import_step for STEP files.

Examples of `kind`:
{type: \"extrude\", sketch: \"<uuid>\", direction: \"reverse\", until: {type: \"through_all\"}, operation: {type: \"cut\"}}
{type: \"hole\", sketch: \"<uuid>\", diameter: 6, depth: {type: \"blind\", depth: 8}}
{type: \"text\", plane: {type: \"face\", face: <reference of a face>}, text: \"V1\", height: 5, depth: 1, operation: \
{type: \"cut\"}}";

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

const THREADS_TAKE_TIME: &str = "\
A real thread takes time whenever this part is built, shown, drawn or exported. Unless it gets printed, the note of a \
hole says the same.";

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
    /// For a hole, instead of `diameter`, `style` and `thread`. The answer tells the numbers, for an insert also how deep
    /// the hole has to be at least.
    screw: Option<Screw>,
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
    /// As in add_feature.
    screw: Option<Screw>,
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
    let AddFeature { base_revision, part, name, mut kind, formulas, screw, after } = arguments;
    refuse_others(&kind)?;
    let hole = screw.map(|screw| screw.fit_into(&mut kind)).transpose()?;
    let id = FeatureId::new();
    let is_slow = matches!(kind, FeatureKind::Thread { .. });
    let feature = Feature { id, name, formulas, ..Feature::new(kind) };
    let command = Command::AddFeature { part, feature, after };
    changes::apply(workspace, base_revision, vec![command], |snapshot| {
        let made = [("feature", json!(id)), ("bodies", json!(bodies_of(snapshot, part, id)))];
        let remark = is_slow.then(|| ("remark", json!(THREADS_TAKE_TIME)));
        made.into_iter().chain(for_screw(hole)).chain(remark).chain(switched_off(snapshot, part, id)).collect()
    })
}

fn edit_feature(workspace: &mut dyn Workspace, arguments: EditFeature) -> Outcome {
    let EditFeature { base_revision, part, feature, mut kind, screw, formulas, off, before } = arguments;
    if formulas.is_some() && kind.is_none() {
        return Err(errors::invalid("formulas: send them together with `kind`"));
    }
    let hole = match (screw, &mut kind) {
        (Some(screw), Some(kind)) => Some(screw.fit_into(kind)?),
        (Some(_), None) => return Err(errors::invalid("screw: send it together with `kind`")),
        (None, _) => None,
    };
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
        std::iter::once(bodies).chain(for_screw(hole)).chain(switched_off(snapshot, part, feature)).collect()
    })
}

fn for_screw(hole: Option<ScrewHole>) -> Option<(&'static str, Value)> {
    Some(("screw", json!(hole?)))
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
