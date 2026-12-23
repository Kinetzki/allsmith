use allsmith_doc_model::{AssemblyId, Command, Instance, InstanceId, Joint, JointId, Transform};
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

const EDIT_ASSEMBLY: &str = "\
Changes an assembly by a list of `edits`, applied in order as one change. An instance is one placed copy of a part, so \
the same part can be used many times.

add_instance puts a part in the assembly. `placement` is {translation: [x, y, z], rotation: [x, y, z, w]}: a unit \
quaternion turns the part, then it is moved. A quarter turn about Z is [0, 0, 0.7071068, 0.7071068], no turn is [0, 0, \
0, 1]. Set `grounded` on the instance that stays put.

add_joint places its `child` instance relative to its `parent` by lining up two frames. A frame is {type: \"origin\"} \
(the part's own origin and axes) or {type: \"shape\", shape: <reference>} with a face or edge from get_topology of that \
part: its Z axis is the face normal or the axis. With `flip` true two faces meet face to face, and faces that look in \
opposite directions on their parts (a left and a right side, a top and a bottom) meet without turning the child. \
Otherwise they look the same way. `motion` is rigid, or gives the current angle or distance along the parent's Z axis. \
A joint overrides the child's own placement. A loop of joints is refused with JOINT_CYCLE.

New instances and joints may get a short label as `id` that other edits in the same call can use. `ids` in the reply \
holds their UUIDs. Check the result with check_interference and render_view.

Pin in a plate:
edits: [{type: \"add_instance\", instance: {id: \"plate\", part: \"<uuid>\", grounded: true}}, {type: \"add_instance\", \
instance: {id: \"pin\", part: \"<uuid>\"}}, {type: \"add_joint\", joint: {parent: {instance: \"plate\", at: {type: \
\"shape\", shape: <reference of a face>}}, child: {instance: \"pin\", at: {type: \"origin\"}}, motion: {type: \
\"rigid\"}}}]";

const CHECK_INTERFERENCE: &str = "\
Lists every pair of instances in an assembly that overlap, `a` and `b`, with the shared `volume` in cubic millimetres. \
Parts that only touch are not listed.";

const GET_BOM: &str = "Returns the bill of materials of an assembly: every part used, with its quantity.";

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
}

impl AssemblyEdit {
    fn command(self, assembly: AssemblyId) -> Command {
        match self {
            Self::AddInstance { instance } => Command::AddInstance { assembly, instance },
            Self::DeleteInstance { instance } => Command::DeleteInstance { assembly, instance },
            Self::PlaceInstance { instance, placement, grounded } => {
                Command::PlaceInstance { assembly, instance, placement, grounded }
            }
            Self::AddJoint { joint } => Command::AddJoint { assembly, joint },
            Self::EditJoint { joint } => Command::EditJoint { assembly, joint },
            Self::DeleteJoint { joint } => Command::DeleteJoint { assembly, joint },
        }
    }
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

pub fn tools() -> Vec<Tool> {
    let with_labels = |schema: &mut Value| schema::allow_labels(schema, &LINKS);
    vec![
        Tool::prepared("edit_assembly", EDIT_ASSEMBLY, |arguments| labels::resolve(arguments, &LINKS), edit_assembly)
            .with_schema(with_labels),
        Tool::design("check_interference", CHECK_INTERFERENCE, check_interference).read_only(),
        Tool::design("get_bom", GET_BOM, get_bom).read_only(),
    ]
}

fn edit_assembly(workspace: &mut dyn Workspace, arguments: EditAssembly, labels: Labels) -> Outcome {
    let EditAssembly { base_revision, assembly, edits } = arguments;
    let commands = edits.into_iter().map(|edit| edit.command(assembly)).collect();
    changes::apply_edits(workspace, base_revision, commands, &labels)
}

fn check_interference(workspace: &mut dyn Workspace, arguments: AssemblyQuery) -> Outcome {
    let revision = workspace.snapshot().revision;
    let overlaps = workspace.interference(arguments.assembly)?;
    Ok(json!({ "revision": revision, "overlaps": to_json(&overlaps)? }))
}

fn get_bom(workspace: &mut dyn Workspace, arguments: AssemblyQuery) -> Outcome {
    let revision = workspace.snapshot().revision;
    let rows = workspace.bill_of_materials(arguments.assembly)?;
    Ok(json!({ "revision": revision, "rows": to_json(&rows)? }))
}
