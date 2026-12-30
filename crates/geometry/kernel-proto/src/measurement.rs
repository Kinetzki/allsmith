use allsmith_doc_model::Point3;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// How two things lie to each other. Lengths are in millimetres, and points are where the things stand.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
pub struct Measurement {
    /// The smallest distance. 0 where they touch, share space, or a face or edge goes through the other thing.
    pub distance: f64,
    /// Where they are closest, first on the one, then on the other. Nothing when they share space.
    pub points: Option<[Point3; 2]>,
    /// Whether two whole things share volume.
    pub shares_space: bool,
    /// Between 0 and 90 degrees, if both have a direction. 0 is parallel, also for an axis and a plane.
    pub angle: Option<f64>,
    /// What else can be told of two faces or edges, such as how far two axes are apart.
    pub between: Vec<DatumDistance>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[ts(export)]
pub struct DatumDistance {
    pub from: Datum,
    pub to: Datum,
    pub distance: f64,
}

/// What a face or edge has besides its surface that distances are taken from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Datum {
    /// A flat face, continued without end.
    Plane,
    /// Of a round face or edge.
    Axis,
    /// A straight edge, continued without end.
    Line,
    /// Of a ball or a round edge.
    Center,
}
