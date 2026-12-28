use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{AssemblyId, DimensionId, DrawingId, InstanceId, PartId, Point2, Point3, ShapeRef, ViewId};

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
}
