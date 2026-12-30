use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{AxisRef, BodyId, FeatureId, Formulas, PlaneRef, ShapeRef, Sketch, reference::is_zero};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Feature {
    #[serde(default = "FeatureId::new")]
    pub id: FeatureId,
    /// Shown in the feature tree. Filled in automatically when empty.
    #[serde(default)]
    pub name: String,
    pub kind: FeatureKind,
    /// Formulas for numbers in `kind`, by their place, such as `distance` or `depth.depth`. The number in that place is
    /// what the formula gives (D140).
    #[serde(default, skip_serializing_if = "Formulas::is_empty")]
    #[ts(optional, as = "Option<Formulas>")]
    pub formulas: Formulas,
    /// Whether it is kept without being built. What needs it is not built either then (D145).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub off: bool,
}

impl Feature {
    /// A step with a new id. It gets its name when it is added.
    pub fn new(kind: FeatureKind) -> Self {
        Self { id: FeatureId::new(), name: String::new(), kind, formulas: Formulas::new(), off: false }
    }

    /// Whether both make the same shape of the same things. Names and the texts of formulas do not count.
    pub fn builds_like(&self, other: &Self) -> bool {
        let (FeatureKind::Sketch { sketch: one }, FeatureKind::Sketch { sketch: two }) = (&self.kind, &other.kind)
        else {
            return self.kind == other.kind;
        };
        let rules = one.constraints.iter().map(|constraint| &constraint.rule);
        (&one.plane, &one.entities) == (&two.plane, &two.entities)
            && rules.eq(two.constraints.iter().map(|constraint| &constraint.rule))
    }
}

/// What a solid-creating feature does with its result.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum BodyOperation {
    #[default]
    NewBody,
    /// `target` defaults to the most recently created body, as in the other variants.
    Join {
        #[serde(default)]
        target: Option<BodyId>,
    },
    Cut {
        #[serde(default)]
        target: Option<BodyId>,
    },
    Intersect {
        #[serde(default)]
        target: Option<BodyId>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ExtrudeDirection {
    #[default]
    Normal,
    Reverse,
    /// Half the distance on each side of the sketch plane.
    Symmetric,
}

/// An end of an extrusion that follows the bodies.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum ExtrudeEnd {
    /// Beyond the body that is cut or shares space with it.
    ThroughAll,
    /// At the plane of a flat face, which has to lie in front of the whole sketch.
    Face {
        face: ShapeRef,
        /// How far it goes past the face. Below 0 it stops before the face.
        #[serde(default, skip_serializing_if = "is_zero")]
        #[ts(optional, as = "Option<f64>")]
        offset: f64,
    },
}

/// The other size of an uneven chamfer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct SecondSize {
    pub distance: f64,
    /// The face on which it is measured. Every one of the edges has to be at it.
    pub on: ShapeRef,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum BooleanOperation {
    Union,
    Cut,
    Intersect,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum HoleDepth {
    Blind { depth: f64 },
    Through,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum HoleStyle {
    #[default]
    Simple,
    Counterbore {
        diameter: f64,
        depth: f64,
    },
    /// `angle` is the full cone angle in degrees.
    Countersink {
        diameter: f64,
        angle: f64,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum FeatureKind {
    Sketch {
        sketch: Sketch,
    },
    Extrude {
        sketch: FeatureId,
        /// Not needed with `until`.
        #[serde(default)]
        distance: f64,
        #[serde(default)]
        direction: ExtrudeDirection,
        /// Where it ends instead of after `distance`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        until: Option<ExtrudeEnd>,
        /// How far it also goes to the other side of the sketch. Only with `distance` and one direction.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        other_side: Option<f64>,
        #[serde(default)]
        operation: BodyOperation,
    },
    Revolve {
        sketch: FeatureId,
        axis: AxisRef,
        /// Degrees, up to 360.
        angle: f64,
        #[serde(default)]
        operation: BodyOperation,
    },
    Sweep {
        profile: FeatureId,
        /// A sketch whose curves form one connected path.
        path: FeatureId,
        #[serde(default)]
        operation: BodyOperation,
    },
    Loft {
        profiles: Vec<FeatureId>,
        #[serde(default)]
        ruled: bool,
        #[serde(default)]
        operation: BodyOperation,
    },
    Fillet {
        edges: Vec<ShapeRef>,
        radius: f64,
    },
    Chamfer {
        edges: Vec<ShapeRef>,
        distance: f64,
        /// Makes it uneven. `distance` is then the size on the other faces.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        second: Option<SecondSize>,
    },
    /// Hollows the body and removes the `openings` faces.
    Shell {
        openings: Vec<ShapeRef>,
        thickness: f64,
        /// Puts the walls around the body, whose surface becomes the inside.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        #[ts(optional, as = "Option<bool>")]
        outward: bool,
    },
    /// Drills against the sketch normal at every free-standing point of the sketch.
    Hole {
        sketch: FeatureId,
        diameter: f64,
        depth: HoleDepth,
        #[serde(default)]
        style: HoleStyle,
        /// Thread callout such as `M6x1`. Annotation only; no thread geometry is modelled.
        #[serde(default)]
        thread: Option<String>,
        #[serde(default)]
        target: Option<BodyId>,
    },
    /// Repeats an extrude, revolve, sweep, loft or hole. `count` includes the original.
    LinearPattern {
        source: FeatureId,
        axis: AxisRef,
        spacing: f64,
        count: u32,
    },
    /// Spreads `count` copies, original included, evenly over `angle` degrees.
    CircularPattern {
        source: FeatureId,
        axis: AxisRef,
        angle: f64,
        count: u32,
    },
    Mirror {
        source: FeatureId,
        plane: PlaneRef,
    },
    Boolean {
        target: BodyId,
        tools: Vec<BodyId>,
        operation: BooleanOperation,
    },
    /// Fixed geometry from a STEP file kept in the project's `imports/` folder.
    Imported {
        file: String,
        source_name: String,
    },
}

impl FeatureKind {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Sketch { .. } => "Sketch",
            Self::Extrude { .. } => "Extrude",
            Self::Revolve { .. } => "Revolve",
            Self::Sweep { .. } => "Sweep",
            Self::Loft { .. } => "Loft",
            Self::Fillet { .. } => "Fillet",
            Self::Chamfer { .. } => "Chamfer",
            Self::Shell { .. } => "Shell",
            Self::Hole { .. } => "Hole",
            Self::LinearPattern { .. } => "Linear pattern",
            Self::CircularPattern { .. } => "Circular pattern",
            Self::Mirror { .. } => "Mirror",
            Self::Boolean { .. } => "Boolean",
            Self::Imported { .. } => "Import",
        }
    }
}
