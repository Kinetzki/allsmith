//! Parts that are made by a table or around a board instead of by hand (D149, D156). Nothing here performs I/O.

mod case;
mod drawing;
mod size;
mod standard;
mod steps;

use allsmith_doc_model::{Color, EntityId, Feature, Material, Part};
use serde_json::Value;
use thiserror::Error;

pub use allsmith_fasteners::StandardKind;
pub use case::{
    BoardComponent, BoardShape, Bulk, CaseChoices, CaseOpening, CaseParts, CasePlan, CaseSizes, MountingHole,
    NeededPart, case, plan_case,
};
pub use standard::standard;

/// A part that is not in a project yet. It consists of ordinary steps.
#[derive(Debug, Clone, PartialEq)]
pub struct Template {
    pub name: String,
    pub color: Option<Color>,
    pub material: Option<Material>,
    pub features: Vec<Feature>,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{field} {reason}")]
pub struct TemplateError {
    pub field: &'static str,
    pub reason: String,
}

fn refused(field: &'static str, reason: impl Into<String>) -> TemplateError {
    TemplateError { field, reason: reason.into() }
}

impl Template {
    /// Whether the part is what this template makes, and nobody has changed it (A742).
    pub fn is(&self, part: &Part) -> bool {
        (&self.name, &self.color, &self.material) == (&part.name, &part.color, &part.material)
            && plain(&self.features) == plain(&part.features)
    }
}

/// The steps with numbers in place of the ids, which are others each time. Ids that are used in the same way get the
/// same numbers.
fn plain(features: &[Feature]) -> Value {
    let mut steps = serde_json::to_value(features).expect("steps have string keys only");
    number_ids(&mut steps, &mut Vec::new());
    steps
}

fn number_ids(value: &mut Value, seen: &mut Vec<EntityId>) {
    match value {
        Value::String(text) => {
            if let Ok(id) = text.parse() {
                let number = seen.iter().position(|known| *known == id).unwrap_or(seen.len());
                if number == seen.len() {
                    seen.push(id);
                }
                *value = number.into();
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|item| number_ids(item, seen)),
        Value::Object(fields) => fields.values_mut().for_each(|field| number_ids(field, seen)),
        _ => {}
    }
}
