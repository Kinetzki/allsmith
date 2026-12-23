use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{ConstraintId, EntityId, PlaneRef, Point2};

/// Closed loops of non-construction curves form the profile. Loops inside a loop are holes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Sketch {
    pub plane: PlaneRef,
    #[serde(default)]
    pub entities: Vec<SketchEntity>,
    #[serde(default)]
    pub constraints: Vec<SketchConstraint>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct SketchEntity {
    #[serde(default = "EntityId::new")]
    pub id: EntityId,
    #[serde(default)]
    pub construction: bool,
    pub geometry: SketchGeometry,
}

/// Curves refer to point entities, so shared corners move together.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum SketchGeometry {
    Point {
        at: Point2,
    },
    Line {
        start: EntityId,
        end: EntityId,
    },
    /// Runs counter-clockwise from `start` to `end`.
    Arc {
        center: EntityId,
        start: EntityId,
        end: EntityId,
    },
    Circle {
        center: EntityId,
        radius: f64,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct SketchConstraint {
    #[serde(default = "ConstraintId::new")]
    pub id: ConstraintId,
    pub rule: ConstraintRule,
}

/// `a` and `b` name points, lines or circular entities as each variant says.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum ConstraintRule {
    /// Two points share a position.
    Coincident {
        a: EntityId,
        b: EntityId,
    },
    /// A point lies on a line, arc or circle.
    PointOn {
        point: EntityId,
        curve: EntityId,
    },
    Horizontal {
        line: EntityId,
    },
    Vertical {
        line: EntityId,
    },
    Parallel {
        a: EntityId,
        b: EntityId,
    },
    Perpendicular {
        a: EntityId,
        b: EntityId,
    },
    /// A line with an arc or circle, or two arcs or circles.
    Tangent {
        a: EntityId,
        b: EntityId,
    },
    /// Two lines of equal length, or two arcs or circles of equal radius.
    Equal {
        a: EntityId,
        b: EntityId,
    },
    /// Between two points, or a point and a line.
    Distance {
        a: EntityId,
        b: EntityId,
        value: f64,
    },
    /// Signed `b.x - a.x` between two points.
    HorizontalDistance {
        a: EntityId,
        b: EntityId,
        value: f64,
    },
    /// Signed `b.y - a.y` between two points.
    VerticalDistance {
        a: EntityId,
        b: EntityId,
        value: f64,
    },
    Radius {
        curve: EntityId,
        value: f64,
    },
    /// Counter-clockwise angle in degrees from line `a` to line `b`.
    Angle {
        a: EntityId,
        b: EntityId,
        degrees: f64,
    },
    Midpoint {
        point: EntityId,
        line: EntityId,
    },
    /// Two points mirrored about a line.
    Symmetric {
        a: EntityId,
        b: EntityId,
        line: EntityId,
    },
    Fixed {
        point: EntityId,
        at: Point2,
    },
}

/// One change inside an `edit_sketch` command.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum SketchEdit {
    SetPlane {
        plane: PlaneRef,
    },
    AddEntity {
        entity: SketchEntity,
    },
    /// Also removes curves and constraints that use the entity. The points of a removed curve stay.
    RemoveEntity {
        entity: EntityId,
    },
    MovePoint {
        point: EntityId,
        to: Point2,
    },
    SetCircleRadius {
        circle: EntityId,
        radius: f64,
    },
    SetConstruction {
        entity: EntityId,
        construction: bool,
    },
    AddConstraint {
        constraint: SketchConstraint,
    },
    RemoveConstraint {
        constraint: ConstraintId,
    },
    /// Changes the number of a distance, radius or angle constraint.
    SetConstraintValue {
        constraint: ConstraintId,
        value: f64,
    },
}
