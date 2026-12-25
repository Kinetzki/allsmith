use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{AssemblyId, BoardId, InstanceId, JointId, PartId, ShapeRef, Transform};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Assembly {
    pub id: AssemblyId,
    pub name: String,
    #[serde(default)]
    pub instances: Vec<Instance>,
    #[serde(default)]
    pub joints: Vec<Joint>,
}

/// What an assembly can place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Member {
    Part(PartId),
    /// With its components.
    Board(BoardId),
}

impl From<PartId> for Member {
    fn from(part: PartId) -> Self {
        Self::Part(part)
    }
}

impl From<BoardId> for Member {
    fn from(board: BoardId) -> Self {
        Self::Board(board)
    }
}

/// `placement` positions grounded and unjointed instances. Joints override it for the others.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(try_from = "WrittenInstance", into = "WrittenInstance")]
#[ts(export)]
pub struct Instance {
    pub id: InstanceId,
    pub name: String,
    #[ts(flatten)]
    pub member: Member,
    pub grounded: bool,
    pub placement: Transform,
}

/// One placed copy of what `part` or `board` names. Exactly one of the two is needed. `placement` positions grounded
/// and unjointed instances. Joints override it for the others.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "Instance")]
struct WrittenInstance {
    #[serde(default = "InstanceId::new")]
    id: InstanceId,
    #[serde(default)]
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    part: Option<PartId>,
    /// Stands there with its components.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    board: Option<BoardId>,
    #[serde(default)]
    grounded: bool,
    #[serde(default)]
    placement: Transform,
}

impl TryFrom<WrittenInstance> for Instance {
    type Error = &'static str;

    fn try_from(written: WrittenInstance) -> Result<Self, Self::Error> {
        let WrittenInstance { id, name, part, board, grounded, placement } = written;
        let member = match (part, board) {
            (Some(part), None) => Member::Part(part),
            (None, Some(board)) => Member::Board(board),
            (None, None) => return Err("missing field `part` or `board`"),
            (Some(_), Some(_)) => return Err("an instance is a `part` or a `board`, not both"),
        };
        Ok(Self { id, name, member, grounded, placement })
    }
}

impl From<Instance> for WrittenInstance {
    fn from(instance: Instance) -> Self {
        let Instance { id, name, member, grounded, placement } = instance;
        let (part, board) = match member {
            Member::Part(part) => (Some(part), None),
            Member::Board(board) => (None, Some(board)),
        };
        Self { id, name, part, board, grounded, placement }
    }
}

/// Places `child` relative to `parent` by lining up their frames.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Joint {
    #[serde(default = "JointId::new")]
    pub id: JointId,
    #[serde(default)]
    pub name: String,
    pub parent: JointFrame,
    pub child: JointFrame,
    /// Turns the child over so that two faces meet. Faces that already look at each other keep
    /// the child as it stands.
    #[serde(default)]
    pub flip: bool,
    pub motion: JointMotion,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct JointFrame {
    pub instance: InstanceId,
    pub at: FrameRef,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum FrameRef {
    /// The part's or board's own origin and axes.
    Origin,
    /// A planar or cylindrical face (Z along its normal or axis), or an edge.
    Shape { shape: ShapeRef },
}

/// Free values are along or about the parent frame's Z axis unless named otherwise.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum JointMotion {
    Rigid,
    Revolute { angle: f64 },
    Slider { distance: f64 },
    Cylindrical { angle: f64, distance: f64 },
    Planar { x: f64, y: f64, angle: f64 },
}
