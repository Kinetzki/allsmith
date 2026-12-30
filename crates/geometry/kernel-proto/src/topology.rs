use allsmith_doc_model::{BodyId, Point3, ShapeRef};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, JsonSchema, TS)]
#[ts(export)]
pub struct Topology {
    pub bodies: Vec<BodyTopology>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[ts(export)]
pub struct BodyTopology {
    pub body: BodyId,
    pub volume: f64,
    pub area: f64,
    /// Where it would balance, if all of it is of the same material.
    pub center: Point3,
    pub bounds_min: Point3,
    pub bounds_max: Point3,
    pub faces: Vec<FaceInfo>,
    pub edges: Vec<EdgeInfo>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SurfaceKind {
    Plane,
    Cylinder,
    Cone,
    Sphere,
    Torus,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum CurveKind {
    Line,
    Circle,
    Other,
}

/// `direction` is the outward normal of a plane, or the axis of a round surface.
/// `x_direction` is perpendicular to it and completes a stable frame at `origin`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[ts(export)]
pub struct FaceInfo {
    pub reference: ShapeRef,
    pub surface: SurfaceKind,
    /// Centre of a plane's face, or a point on the axis level with the face's middle.
    pub origin: Point3,
    pub direction: Point3,
    pub x_direction: Point3,
    pub area: f64,
    pub radius: Option<f64>,
}

/// `direction` runs along a line, or is the axis of a circle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[ts(export)]
pub struct EdgeInfo {
    pub reference: ShapeRef,
    pub curve: CurveKind,
    pub start: Point3,
    pub end: Point3,
    /// Midpoint of a line, or centre of a circle or arc.
    pub origin: Point3,
    pub direction: Point3,
    pub x_direction: Point3,
    pub length: f64,
    pub radius: Option<f64>,
}

/// Where a sketch lies. Its X runs along `x_direction` and its Y along `normal` x `x_direction`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[ts(export)]
pub struct SketchPlane {
    pub origin: Point3,
    pub x_direction: Point3,
    pub normal: Point3,
}
