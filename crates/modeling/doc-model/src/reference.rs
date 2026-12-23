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
    Face {
        face: ShapeRef,
    },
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
