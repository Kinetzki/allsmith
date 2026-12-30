use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{EntityId, FeatureId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ShapeKind {
    Face,
    Edge,
}

/// A saved reference to a face or edge that survives rebuilds.
///
/// `name` says which operation created the shape. `neighbors` holds the names of the adjacent
/// faces when the reference was taken, which tells apart pieces that share a name after a split.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct ShapeRef {
    pub kind: ShapeKind,
    pub name: String,
    #[serde(default)]
    pub neighbors: Vec<String>,
}

/// A body, identified by the feature that created it. Patterns can create several.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct BodyId {
    pub feature: FeatureId,
    #[serde(default)]
    pub index: u32,
}

/// `offset` moves a plane along its normal.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum PlaneRef {
    Xy {
        #[serde(default)]
        offset: f64,
    },
    Xz {
        #[serde(default)]
        offset: f64,
    },
    Yz {
        #[serde(default)]
        offset: f64,
    },
    /// On a flat face. The normal points out of the body.
    Face {
        face: ShapeRef,
        #[serde(default, skip_serializing_if = "is_zero")]
        #[ts(optional, as = "Option<f64>")]
        offset: f64,
    },
    /// Midway between two parallel flat faces, with the normal of the first.
    Middle {
        first: ShapeRef,
        second: ShapeRef,
        #[serde(default, skip_serializing_if = "is_zero")]
        #[ts(optional, as = "Option<f64>")]
        offset: f64,
    },
    /// Another plane, turned around an axis. It is moved to the axis first, unless the axis crosses it.
    Turned {
        from: BasePlane,
        around: AxisRef,
        /// Degrees from -360 to 360, counter-clockwise when the axis points at you.
        angle: f64,
        #[serde(default, skip_serializing_if = "is_zero")]
        #[ts(optional, as = "Option<f64>")]
        offset: f64,
    },
}

impl PlaneRef {
    /// The plane of a flat face.
    pub fn on(face: ShapeRef) -> Self {
        Self::Face { face, offset: 0.0 }
    }
}

/// What a turned plane starts from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum BasePlane {
    // With braces serde refuses an `offset` here, without them it drops it.
    Xy {},
    Xz {},
    Yz {},
    Face { face: ShapeRef },
}

pub(crate) fn is_zero(value: &f64) -> bool {
    *value == 0.0
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum AxisRef {
    X,
    Y,
    Z,
    SketchLine { sketch: FeatureId, line: EntityId },
    Edge { edge: ShapeRef },
}
