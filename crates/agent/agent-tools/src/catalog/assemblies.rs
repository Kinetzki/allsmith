use allsmith_doc_model::{AssemblyId, Command, Instance, InstanceId, Joint, JointId, PartId, Transform};
use allsmith_session::{
    BoxedComponent, ComponentName, Exchanged, InterferenceReport, ProjectView, Repeated, Repetition,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::topology;
use crate::{
    changes::{self, to_json},
    errors,
    labels::{self, Labels},
    pages, schema,
    tool::{Outcome, Tool},
    workspace::Workspace,
};

const EDIT_ASSEMBLY: &str = "\
Changes an assembly by `edits`, applied in order as one change. An instance is one placed copy of a part or board.

add_instance takes a `part` or a `board`. `placement` is {translation: [x, y, z], rotation: [x, y, z, w]}: a unit \
quaternion turns it, then it is moved. A quarter turn about Z is [0, 0, 0.7071068, 0.7071068], no turn is [0, 0, \
0, 1]. Set `grounded` on the instance that stays put.

add_joint places its `child` instance relative to its `parent` by lining up two frames. A frame is {type: \"origin\"} \
(its own origin and axes) or {type: \"shape\", shape: <reference>} with a face or edge from get_topology of its part or \
board: its Z axis is the face normal or the axis. With `flip` true two faces meet face to face, and faces that look in \
opposite directions on their parts (a top and a bottom) meet without turning the child. Otherwise they look the same \
way. `motion` is rigid, or gives the current angle or distance along the parent's Z axis. A joint overrides the \
child's own placement. A loop of joints is refused with JOINT_CYCLE.

exchange_part puts another part in the place of `instances`. A joint goes over if exactly one face or edge of the new \
part lies where the old one was. `lost` names the others and why; edit or delete them. repeat_instance puts more of \
the same at every hole like the one it sits at, or at the `places` you name, each with its own joint. `taken` names \
those that were there already. Either comes alone in `edits`.

New instances and joints may get a label as `id` for other edits in the same call; `ids` holds their UUIDs. Check the \
result with check_interference and render_view.

Pin in a plate:
edits: [{type: \"add_instance\", instance: {id: \"plate\", part: \"<uuid>\", grounded: true}}, {type: \"add_instance\", \
instance: {id: \"pin\", part: \"<uuid>\"}}, {type: \"add_joint\", joint: {parent: {instance: \"plate\", at: {type: \
\"shape\", shape: <reference of a face>}}, child: {instance: \"pin\", at: {type: \"origin\"}}, motion: {type: \
\"rigid\"}}}]";

const CHECK_INTERFERENCE: &str = "\
Lists every pair in an assembly that overlaps, with the shared `volume` in cubic millimetres. `a` and `b` are \
instances. `a_component` and `b_component` name what lies on a board, such as U3, and are missing where the board \
itself or a part is meant. Things that only touch are not listed, and neither is what lies on one board among itself.

With `gap`, up to 10, `too_close` tells which pairs come closer to each other than that many millimetres without \
touching: how many in `total`, and the closest ones in `first`, each with its `distance` and where that is, in \
`points` on `a` and on `b`.

`unknown_heights` lists components that were not compared, because they have no 3D shape and nobody has said how high \
they are. Enter it with edit_board, set_height, or add the shape with add_shape, and check again. `boxes` lists those \
whose 3D shape cannot be used or is still loading, so that a simple body of that height was compared in its place. \
`uncertain_heights` lists those that were compared with the 3D shape of a similar part, which can be lower than the \
real one. Enter their heights as well. \
`without_body` lists boards without a usable outline.";

const GET_BOM: &str = "\
Returns the bill of materials of an assembly: every part and board used, with its number and quantity. The number also \
stands in the circles and in the parts list of a drawing. A board is one row, whatever is on it.";

/// Fields of instances, joints and edits that name an instance or joint.
const LINKS: [&str; 2] = ["instance", "joint"];

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum AssemblyEdit {
    AddInstance {
        instance: Instance,
    },
    /// Also removes the instance's joints.
    DeleteInstance {
        instance: InstanceId,
    },
    /// Moves an instance. Joints still win over the placement.
    PlaceInstance {
        instance: InstanceId,
        placement: Transform,
        grounded: bool,
    },
    AddJoint {
        joint: Joint,
    },
    /// Replaces the joint that has the same id.
    EditJoint {
        joint: Joint,
    },
    DeleteJoint {
        joint: JointId,
    },
    /// Puts another part in the place of these instances. Alone in its call.
    ExchangePart {
        instances: Vec<InstanceId>,
        part: PartId,
    },
    /// Adds instances at more places like that of this one. Alone in its call.
    RepeatInstance(Repetition),
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct EditAssembly {
    /// The `revision` of the last result you read.
    base_revision: u64,
    assembly: AssemblyId,
    edits: Vec<AssemblyEdit>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct AssemblyQuery {
    assembly: AssemblyId,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct CheckInterference {
    assembly: AssemblyId,
    /// In millimetres, up to 10. When left out, only what overlaps is listed.
    gap: Option<f64>,
}

pub fn tools() -> Vec<Tool> {
    let with_labels = |schema: &mut Value| schema::allow_labels(schema, &LINKS);
    vec![
        Tool::prepared("edit_assembly", EDIT_ASSEMBLY, |arguments| labels::resolve(arguments, &LINKS), edit_assembly)
            .with_schema(with_labels),
        Tool::reading("check_interference", CHECK_INTERFERENCE, check_interference),
        Tool::reading("get_bom", GET_BOM, get_bom),
    ]
}

fn edit_assembly(workspace: &mut dyn Workspace, arguments: EditAssembly, labels: Labels) -> Outcome {
    let EditAssembly { base_revision, assembly, edits } = arguments;
    let (is_alone, mut commands) = (edits.len() == 1, Vec::new());
    for (index, edit) in edits.into_iter().enumerate() {
        commands.push(match edit {
            AssemblyEdit::AddInstance { instance } => Command::AddInstance { assembly, instance },
            AssemblyEdit::DeleteInstance { instance } => Command::DeleteInstance { assembly, instance },
            AssemblyEdit::PlaceInstance { instance, placement, grounded } => {
                Command::PlaceInstance { assembly, instance, placement, grounded }
            }
            AssemblyEdit::AddJoint { joint } => Command::AddJoint { assembly, joint },
            AssemblyEdit::EditJoint { joint } => Command::EditJoint { assembly, joint },
            AssemblyEdit::DeleteJoint { joint } => Command::DeleteJoint { assembly, joint },
            AssemblyEdit::ExchangePart { instances, part } if is_alone => {
                let Exchanged { outcome, kept, lost } =
                    workspace.exchange_part(base_revision, assembly, instances, part)?;
                let more = vec![("kept", pages::first_of(&kept)?), ("lost", pages::first_if_any(&lost)?)];
                return changes::describe(&workspace.view().snapshot(), &outcome, more);
            }
            AssemblyEdit::RepeatInstance(repetition) if is_alone => {
                let Repeated { outcome, made, taken } =
                    workspace.repeat_instance(base_revision, assembly, repetition)?;
                let more = vec![("made", pages::first_of(&made)?), ("taken", pages::first_if_any(&taken)?)];
                return changes::describe(&workspace.view().snapshot(), &outcome, more);
            }
            AssemblyEdit::ExchangePart { .. } | AssemblyEdit::RepeatInstance(_) => {
                return Err(errors::invalid(format!("edits[{index}] has to be the only edit in its call")));
            }
        });
    }
    changes::apply_edits(workspace, base_revision, commands, &labels)
}

fn check_interference(view: &ProjectView<'_>, arguments: CheckInterference) -> Outcome {
    let InterferenceReport { overlaps, too_close, unknown_heights, uncertain_heights, boxes, without_body } =
        view.interference(arguments.assembly, arguments.gap.unwrap_or_default())?;
    let total = overlaps.len();
    let overlaps = overlaps.iter().map(|found| {
        let shown = json!({ "a": found.a, "b": found.b, "volume": found.volume });
        with_components(shown, &found.a_component, &found.b_component)
    });
    let overlaps = pages::first_of(&overlaps.collect::<Vec<_>>())?["first"].take();
    let mut reply = json!({
        "revision": view.revision(),
        "overlaps": overlaps,
        "total": total,
        "unknown_heights": boxed(&unknown_heights),
        "uncertain_heights": boxed(&uncertain_heights),
        "boxes": boxed(&boxes),
        "without_body": without_body,
    });
    if arguments.gap.is_some() {
        let too_close = too_close.iter().map(|found| {
            let mut shown = json!({ "a": found.a, "b": found.b, "distance": found.distance, "points": found.points });
            topology::round(&mut shown, 4);
            with_components(shown, &found.a_component, &found.b_component)
        });
        reply["too_close"] = pages::first_of(&too_close.collect::<Vec<_>>())?;
    }
    Ok(reply)
}

fn with_components(mut pair: Value, a: &Option<ComponentName>, b: &Option<ComponentName>) -> Value {
    for (name, component) in [("a_component", a), ("b_component", b)] {
        if let Some(component) = component {
            pair[name] = json!(component_name(component));
        }
    }
    pair
}

/// Something without a reference, such as a mounting hole, is called by its item.
pub fn component_name(component: &ComponentName) -> &str {
    if component.reference.is_empty() { &component.item } else { &component.reference }
}

/// Those of one instance with the same reason together, because hundreds can have the same.
pub fn boxed(components: &[BoxedComponent]) -> Vec<Value> {
    let mut groups: Vec<(&BoxedComponent, Vec<&str>)> = Vec::new();
    for found in components {
        let name = component_name(&found.component);
        match groups.iter_mut().find(|(first, _)| first.instance == found.instance && first.reason == found.reason) {
            Some((_, names)) => names.push(name),
            None => groups.push((found, vec![name])),
        }
    }
    groups
        .iter()
        .map(|(first, names)| json!({ "instance": first.instance, "reason": first.reason, "components": names }))
        .collect()
}

fn get_bom(view: &ProjectView<'_>, arguments: AssemblyQuery) -> Outcome {
    let rows = view.bill_of_materials(arguments.assembly)?;
    Ok(json!({ "revision": view.revision(), "rows": to_json(&rows)? }))
}
