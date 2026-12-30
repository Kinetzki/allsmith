use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A number of the project that formulas can use by its name (D139).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct NamedNumber {
    pub name: String,
    pub formula: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    #[ts(optional, as = "Option<String>")]
    pub note: String,
    /// What the formula gives, in millimetres or degrees.
    pub value: f64,
}

/// One change to the named numbers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum NumberEdit {
    /// Adds a number, or changes the one with this name.
    Set {
        /// Begins with a letter, followed by letters, digits and `_`.
        name: String,
        /// Such as `2`, `1/2 in` or `2 * wall + 0.3`.
        formula: String,
        /// What it is for. Stays as it is when left out, and an empty one removes it.
        #[serde(default)]
        #[ts(optional)]
        note: Option<String>,
    },
    /// Every formula that uses the number follows.
    Rename { name: String, to: String },
    /// Refused as long as a formula uses the number.
    Delete { name: String },
}
