use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A problem the user decided to live with (D53). It counts again as soon as one of its items looks different (A132).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct AcceptedProblem {
    /// The broken rule, such as `clearance`.
    pub rule: String,
    /// The names of the items at it, sorted. Together with the rule they tell it from all others in the document.
    pub items: Vec<String>,
    /// A checksum of what the items looked like.
    pub looks: String,
    pub note: String,
}

impl AcceptedProblem {
    pub fn is_about(&self, rule: &str, items: &[String]) -> bool {
        self.rule == rule && self.items == items
    }
}
