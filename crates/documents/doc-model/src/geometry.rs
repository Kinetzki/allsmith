use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub type Point2 = [f64; 2];
pub type Point3 = [f64; 3];

/// A rigid placement: rotate by the unit quaternion `[x, y, z, w]`, then translate.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Transform {
    pub translation: Point3,
    pub rotation: [f64; 4],
}

impl Transform {
    pub const IDENTITY: Self = Self { translation: [0.0; 3], rotation: [0.0, 0.0, 0.0, 1.0] };
}

impl Default for Transform {
    fn default() -> Self {
        Self::IDENTITY
    }
}
