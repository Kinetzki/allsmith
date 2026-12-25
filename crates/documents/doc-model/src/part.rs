use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{Feature, PartId};

/// Features build in order, and each may refer only to earlier ones.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Part {
    pub id: PartId,
    pub name: String,
    #[serde(default)]
    pub features: Vec<Feature>,
}
