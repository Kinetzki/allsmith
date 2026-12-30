use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{Color, Feature, Material, PartId};

/// Features build in order, and each may refer only to earlier ones.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Part {
    pub id: PartId,
    pub name: String,
    /// Whether it gets no file when several parts are exported at once. Only the file of a part that is left out says
    /// so, and all others stay as they are (A555).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub left_out_of_export: bool,
    /// Grey if there is none (A744).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub color: Option<Color>,
    /// Without one, nobody can say what the part weighs (D150).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub material: Option<Material>,
    #[serde(default)]
    pub features: Vec<Feature>,
}

impl Part {
    pub fn new(id: PartId, name: impl Into<String>) -> Self {
        let name = name.into();
        Self { id, name, left_out_of_export: false, color: None, material: None, features: Vec::new() }
    }
}
