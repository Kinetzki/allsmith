use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{DimensionTarget, NoteId, Point2, ViewId};

/// A text or a surface mark on a drawing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Note {
    #[serde(default = "NoteId::new")]
    pub id: NoteId,
    /// The view that it moves along with. Left out, it stands on the sheet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub view: Option<ViewId>,
    /// The edge or face in its view that it points to. Left out, it has no leader.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub on: Option<DimensionTarget>,
    /// The upper left corner of a text, or the tip of a surface mark. Counted from the centre of its view, or from the
    /// lower left corner of the sheet when it has none.
    pub at: Point2,
    pub kind: NoteKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum NoteKind {
    /// Up to 500 characters in up to 10 lines.
    Text { text: String },
    /// How rough a surface may be, in the form of ISO 1302.
    Surface {
        #[serde(default)]
        removal: Removal,
        /// The mean roughness Ra in micrometres, such as 3.2.
        ra: f64,
    },
}

/// Whether material has to be taken off to make a surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Removal {
    #[default]
    Either,
    Required,
    NotAllowed,
}
