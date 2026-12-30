//! A step at another place among the others.

use std::collections::BTreeSet;

use crate::{
    DocError, Feature, FeatureId,
    dependencies::needs,
    lookup::{position, remove},
    validate::values::{ensure, invalid},
};

/// The steps with one of them before another, or at the end. Each still has to find what it needs (A723).
pub(crate) fn moved(steps: &[Feature], id: FeatureId, before: Option<FeatureId>) -> Result<Vec<Feature>, DocError> {
    ensure(before != Some(id), "before", "must be another step")?;
    let mut moved = steps.to_vec();
    let step = remove(&mut moved, id)?;
    let at = before.map_or(Ok(moved.len()), |other| position(&moved, other))?;
    moved.insert(at, step);
    for (index, step) in steps.iter().enumerate() {
        let now = position(&moved, step.id)?;
        let needed: BTreeSet<_> = needs(steps, index).into_iter().collect();
        if let Some(other) = moved[now..].iter().find(|other| needed.contains(&other.id)) {
            let reason = if step.id == id {
                format!("it has to stay behind {}, which it needs", other.name)
            } else {
                format!("it has to stay before {}, which needs it", step.name)
            };
            return Err(invalid("before", reason));
        }
        if needed != needs(&moved, now).into_iter().collect() {
            return Err(invalid("before", format!("{} would then work on another body", step.name)));
        }
    }
    Ok(moved)
}
