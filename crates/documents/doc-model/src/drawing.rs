use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{AssemblyId, DimensionId, DrawingId, Fit, InstanceId, Note, PartId, Point2, Point3, ShapeRef, ViewId};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Drawing {
    pub id: DrawingId,
    pub name: String,
    #[serde(default)]
    pub sheet: Sheet,
    #[serde(default)]
    pub title_block: TitleBlock,
    #[serde(default)]
    pub views: Vec<DrawingView>,
    #[serde(default)]
    pub dimensions: Vec<Dimension>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<Note>>")]
    pub notes: Vec<Note>,
    /// Lists every part of the assembly that the first view of one shows, above the title block.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub parts_list: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ProjectionAngle {
    #[default]
    First,
    Third,
}

/// `scale` is paper size over model size, so 0.5 means 1:2.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Sheet {
    pub width: f64,
    pub height: f64,
    pub scale: f64,
    #[serde(default)]
    pub projection: ProjectionAngle,
}

impl Default for Sheet {
    /// A3 landscape at 1:1.
    fn default() -> Self {
        Self { width: 420.0, height: 297.0, scale: 1.0, projection: ProjectionAngle::First }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields, default)]
#[ts(export)]
pub struct TitleBlock {
    pub title: String,
    pub number: String,
    pub revision: String,
    pub author: String,
    pub date: String,
    pub material: String,
    /// What holds for every dimension without a tolerance of its own, such as `ISO 2768-m`.
    #[serde(skip_serializing_if = "String::is_empty")]
    #[ts(optional, as = "Option<String>")]
    pub tolerances: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", content = "id", rename_all = "snake_case")]
#[ts(export)]
pub enum ModelRef {
    Part(PartId),
    Assembly(AssemblyId),
}

/// `position` is the view centre on the sheet in millimetres from the lower-left corner.
/// Projected views keep their alignment with the parent, use only the free axis and move along with the parent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct DrawingView {
    #[serde(default = "ViewId::new")]
    pub id: ViewId,
    #[serde(default)]
    pub name: String,
    pub position: Point2,
    pub kind: ViewKind,
    #[serde(default, skip_serializing_if = "ViewLines::is_usual")]
    #[ts(optional, as = "Option<ViewLines>")]
    pub lines: ViewLines,
    /// Only for an assembly: numbers in circles that point to its parts, the same as in the bill of materials. `{}`
    /// shows them where there is room for them. An instance named here has its number at that place, counted from the
    /// centre of the view.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub part_numbers: Option<BTreeMap<InstanceId, Point2>>,
}

impl DrawingView {
    pub fn new(kind: ViewKind, position: Point2) -> Self {
        let (id, name) = (ViewId::new(), String::new());
        Self { id, name, position, kind, lines: ViewLines::USUAL, part_numbers: None }
    }
}

/// What a view shows beside its visible edges and outlines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields, default)]
#[ts(export)]
pub struct ViewLines {
    /// Edges behind other faces, as dashed lines. They make an isometric view hard to read.
    pub hidden: bool,
    /// Edges where two faces join smoothly, such as at the start of a rounding, as thin lines.
    pub smooth: bool,
}

impl ViewLines {
    pub const USUAL: Self = Self { hidden: true, smooth: false };

    pub fn is_usual(&self) -> bool {
        *self == Self::USUAL
    }
}

impl Default for ViewLines {
    fn default() -> Self {
        Self::USUAL
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum ViewKind {
    Base {
        model: ModelRef,
        direction: ViewDirection,
        /// Only for an assembly: how far it is pulled apart, from 0 to 1. 0 when left out.
        #[serde(default, skip_serializing_if = "is_put_together")]
        #[ts(optional, as = "Option<f64>")]
        exploded: f64,
    },
    Projected {
        parent: ViewId,
        side: ViewSide,
    },
    /// Cuts the parent's model and looks against `normal`.
    Section {
        parent: ViewId,
        origin: Point3,
        normal: Point3,
    },
}

/// Then the field stays out of the file, so that drawings from before it do not change (A481).
fn is_put_together(exploded: &f64) -> bool {
    *exploded == 0.0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ViewDirection {
    Front,
    Back,
    Top,
    Bottom,
    Left,
    Right,
    Isometric,
}

/// Where the projected view sits on the sheet relative to its parent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ViewSide {
    Left,
    Right,
    Above,
    Below,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Dimension {
    #[serde(default = "DimensionId::new")]
    pub id: DimensionId,
    pub view: ViewId,
    pub kind: DimensionKind,
    /// Text position on the sheet, relative to the view centre.
    pub text_at: Point2,
    /// How far the real size may be from the one that is shown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub tolerance: Option<DimensionTolerance>,
}

impl Dimension {
    pub fn new(view: ViewId, kind: DimensionKind, text_at: Point2) -> Self {
        Self { id: DimensionId::new(), view, kind, text_at, tolerance: None }
    }
}

/// In millimetres, or in degrees for an angle.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum DimensionTolerance {
    /// The same both ways, such as 0.1 for ±0.1.
    Both { value: f64 },
    /// Such as 0.2 and -0.1. Both may be on the same side.
    Limits { upper: f64, lower: f64 },
    /// By ISO 286, for a length, a diameter or a hole. The sheet adds its values up to a size of 120 mm.
    Fit { code: Fit },
}

/// `instance` is set only when the view shows an assembly.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct DimensionTarget {
    #[serde(default)]
    pub instance: Option<InstanceId>,
    pub shape: ShapeRef,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum DimensionKind {
    /// The length of `a`, or the distance from `a` to `b`.
    Linear {
        a: DimensionTarget,
        #[serde(default)]
        b: Option<DimensionTarget>,
    },
    /// `edge` is a circular edge, or the face of a cylinder or sphere.
    Radial {
        edge: DimensionTarget,
    },
    /// `edge` is a circular edge, or the face of a cylinder or sphere.
    Diameter {
        edge: DimensionTarget,
    },
    Angle {
        a: DimensionTarget,
        b: DimensionTarget,
    },
    /// What to drill: how many holes, their diameter or thread, their depth and their head, as the hole step says it.
    /// `edge` is a round edge or face of one of the holes.
    Hole {
        edge: DimensionTarget,
    },
}
