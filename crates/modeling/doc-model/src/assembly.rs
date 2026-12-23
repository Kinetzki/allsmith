use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{AssemblyId, InstanceId, JointId, PartId, ShapeRef, Transform};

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

/// `placement` positions grounded and unjointed instances. Joints override it for the others.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Instance {
    #[serde(default = "InstanceId::new")]
    pub id: InstanceId,
    #[serde(default)]
    pub name: String,
    pub part: PartId,
    #[serde(default)]
    pub grounded: bool,
    #[serde(default)]
    pub placement: Transform,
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
    /// The part's own origin and axes.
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
