use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{AxisRef, BodyId, FeatureId, PlaneRef, ShapeRef, Sketch};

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
        distance: f64,
        #[serde(default)]
        direction: ExtrudeDirection,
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
    },
    /// Hollows the body inward and removes the `openings` faces.
    Shell {
        openings: Vec<ShapeRef>,
        thickness: f64,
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
