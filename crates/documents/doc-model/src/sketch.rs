use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{ConstraintId, EntityId, Formulas, PlaneRef, Point2, ShapeRef};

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

impl Sketch {
    /// The curves that follow edges of the body, each with its edge.
    pub fn followers(&self) -> impl Iterator<Item = (&SketchEntity, &ShapeRef)> {
        self.entities.iter().filter_map(|entity| Some((entity, entity.follows.as_ref()?)))
    }

    /// The curves that follow edges, and the points that they need. All of them lie where the body wants them.
    pub fn given(&self) -> BTreeSet<EntityId> {
        self.followers().flat_map(|(curve, _)| curve.geometry.points().into_iter().chain([curve.id])).collect()
    }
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
    /// The edge of the body that a line, arc or circle follows. It is put where the edge is, whatever `geometry` says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub follows: Option<ShapeRef>,
}

impl SketchEntity {
    pub fn new(geometry: SketchGeometry) -> Self {
        Self { id: EntityId::new(), construction: false, geometry, follows: None }
    }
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
    /// What the number of a distance, radius, diameter or angle follows, such as `2 * wall`. The number in `rule` can then be any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub formula: Option<String>,
}

impl SketchConstraint {
    pub fn new(rule: ConstraintRule) -> Self {
        Self { id: ConstraintId::new(), rule, formula: None }
    }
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
    Diameter {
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

impl ConstraintRule {
    /// The number of a distance, radius, diameter or angle.
    pub fn number(&self) -> Option<f64> {
        self.clone().number_mut().copied()
    }

    pub(crate) fn number_mut(&mut self) -> Option<&mut f64> {
        match self {
            Self::Distance { value, .. }
            | Self::HorizontalDistance { value, .. }
            | Self::VerticalDistance { value, .. }
            | Self::Radius { value, .. }
            | Self::Diameter { value, .. }
            | Self::Angle { degrees: value, .. } => Some(value),
            Self::Coincident { .. }
            | Self::PointOn { .. }
            | Self::Horizontal { .. }
            | Self::Vertical { .. }
            | Self::Parallel { .. }
            | Self::Perpendicular { .. }
            | Self::Tangent { .. }
            | Self::Equal { .. }
            | Self::Midpoint { .. }
            | Self::Symmetric { .. }
            | Self::Fixed { .. } => None,
        }
    }
}

/// One change inside an `edit_sketch` command.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum SketchEdit {
    SetPlane {
        plane: PlaneRef,
        /// Formulas for numbers of the plane, by their place in the step: {"sketch.plane.offset": "2 * wall"}. When left
        /// out, one stays as long as its number is the same.
        #[serde(default)]
        #[ts(optional)]
        formulas: Option<Formulas>,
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
    /// Gives a line, arc or circle other points or another radius, but no other type. It keeps its id, and with it its
    /// constraints and what is built on it.
    Reshape {
        entity: EntityId,
        geometry: SketchGeometry,
    },
    SetConstruction {
        entity: EntityId,
        construction: bool,
    },
    /// Lets go of the edge that a curve follows. The curve stays where it is, and can be changed from then on.
    LetGo {
        entity: EntityId,
    },
    AddConstraint {
        constraint: SketchConstraint,
    },
    RemoveConstraint {
        constraint: ConstraintId,
    },
    /// Changes the number of a distance, radius, diameter or angle constraint, and ends its formula.
    SetConstraintValue {
        constraint: ConstraintId,
        value: f64,
    },
    /// Lets the number of a distance, radius, diameter or angle constraint follow a formula.
    SetConstraintFormula {
        constraint: ConstraintId,
        formula: String,
    },
}
