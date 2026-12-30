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

/// The second direction of a row, which makes it a grid.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct SecondRow {
    pub axis: AxisRef,
    pub spacing: f64,
    pub count: u32,
}

/// What happens to a body as a whole.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum BodyMotion {
    Move {
        #[serde(default)]
        x: f64,
        #[serde(default)]
        y: f64,
        #[serde(default)]
        z: f64,
    },
    /// Degrees from -360 to 360, counter-clockwise when the axis points at you.
    Turn {
        axis: AxisRef,
        angle: f64,
    },
    Mirror {
        plane: PlaneRef,
    },
    /// Makes it `factor` times as large, seen from the origin of the part.
    Scale {
        factor: f64,
    },
}

/// What stays of a body that is split. The front is where the plane points to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum KeptHalves {
    #[default]
    Both,
    Front,
    Back,
}

/// What of a line of text stands at its place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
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
        #[serde(default)]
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
    /// One line of letters, in the font of drawings. They rise from the plane to where it points. With cut and intersect
    /// they go the other way, into the body on which the plane lies.
    Text {
        plane: PlaneRef,
        text: String,
        /// That of a capital letter.
        height: f64,
        /// How far the letters rise from the plane or go into the body.
        depth: f64,
        /// Where the text stands on the plane. The letters stand on `y`.
        #[serde(default)]
        x: f64,
        #[serde(default)]
        y: f64,
        #[serde(default)]
        align: TextAlign,
        /// Degrees from -360 to 360, counter-clockwise around (`x`, `y`).
        #[serde(default)]
        angle: f64,
        /// Goes to the other side of the plane.
        #[serde(default)]
        reverse: bool,
        #[serde(default)]
        operation: BodyOperation,
    },
    /// Cuts a real metric thread into a whole round face: the side of a shaft, which is then as thick as the screw, or of
    /// a hole, which then has the size for cutting the thread.
    Thread {
        face: ShapeRef,
        pitch: f64,
        /// How far the thread goes. Without it, it is as long as the face.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        length: Option<f64>,
        /// Begins at the other end of the face.
        #[serde(default)]
        from_end: bool,
        #[serde(default)]
        left_handed: bool,
        /// How far the thread stands back from the exact one all around, so that a printed one can be turned.
        #[serde(default)]
        play: f64,
    },
    /// Repeats extrudes, revolves, sweeps, lofts, holes and texts together. `count` includes the original.
    LinearPattern {
        #[serde(with = "one_or_more")]
        #[schemars(with = "OneOrMore")]
        #[ts(type = "FeatureId | Array<FeatureId>")]
        source: Vec<FeatureId>,
        axis: AxisRef,
        spacing: f64,
        count: u32,
        /// Repeats the whole row in another direction. Both counts together make 1000 places at most.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        second: Option<SecondRow>,
    },
    /// Spreads `count` copies, original included, evenly over `angle` degrees.
    CircularPattern {
        #[serde(with = "one_or_more")]
        #[schemars(with = "OneOrMore")]
        #[ts(type = "FeatureId | Array<FeatureId>")]
        source: Vec<FeatureId>,
        axis: AxisRef,
        angle: f64,
        count: u32,
    },
    Mirror {
        #[serde(with = "one_or_more")]
        #[schemars(with = "OneOrMore")]
        #[ts(type = "FeatureId | Array<FeatureId>")]
        source: Vec<FeatureId>,
        plane: PlaneRef,
    },
    /// Moves, turns, mirrors or scales whole bodies. They keep their ids and the names of their faces.
    MoveBodies {
        bodies: Vec<BodyId>,
        motion: BodyMotion,
        /// With copies, up to 100, the bodies stay where they are. Each copy goes one motion further than the one before.
        #[serde(default, skip_serializing_if = "is_none")]
        #[ts(optional, as = "Option<u32>")]
        copies: u32,
    },
    /// Cuts a body along a plane. The half in front keeps the id of the body, and the other one is a new body.
    SplitBody {
        body: BodyId,
        plane: PlaneRef,
        #[serde(default)]
        keep: KeptHalves,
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
            Self::Text { .. } => "Text",
            Self::Thread { .. } => "Thread",
            Self::LinearPattern { .. } => "Linear pattern",
            Self::CircularPattern { .. } => "Circular pattern",
            Self::Mirror { .. } => "Mirror",
            Self::MoveBodies { .. } => "Move",
            Self::SplitBody { .. } => "Split",
            Self::Boolean { .. } => "Boolean",
            Self::Imported { .. } => "Import",
        }
    }
}

fn is_none(copies: &u32) -> bool {
    *copies == 0
}

/// A single step is written without a list, as in the files of earlier versions.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
#[serde(expecting = "expected the id of a step or a list of them")]
enum OneOrMore {
    One(FeatureId),
    More(Vec<FeatureId>),
}

mod one_or_more {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    use super::{FeatureId, OneOrMore};

    pub fn serialize<S: Serializer>(steps: &[FeatureId], serializer: S) -> Result<S::Ok, S::Error> {
        if let [step] = steps { step.serialize(serializer) } else { steps.serialize(serializer) }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<FeatureId>, D::Error> {
        Ok(match OneOrMore::deserialize(deserializer)? {
            OneOrMore::One(step) => vec![step],
            OneOrMore::More(steps) => steps,
        })
    }
}
