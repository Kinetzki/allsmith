use allsmith_doc_model::{FeatureId, limits::MAX_PATTERN_COUNT};
use allsmith_occt_bridge::{Origin, transformed};
use glam::{DAffine3, DVec3};

use super::combine;
use crate::{
    datum::Axis,
    error::{Attempt, Rejection, Result, positive, rejected},
    named::{NamedShape, kept_name},
    placement::{rotation, rows},
    state::PartState,
};

pub fn linear(axis: Axis, spacing: f64, count: u32) -> Result<Vec<DAffine3>> {
    positive("the spacing", spacing)?;
    check_count(count)?;
    let step = DVec3::from_array(axis.direction) * spacing;
    Ok((1..count).map(|copy| DAffine3::from_translation(step * f64::from(copy))).collect())
}

/// Copies fill a full turn without a double at the start. In a part turn the last one stands
/// at `angle`.
pub fn circular(axis: Axis, angle: f64, count: u32) -> Result<Vec<DAffine3>> {
    positive("the angle", angle)?;
    check_count(count)?;
    if angle > 360.0 {
        return Err(rejected("the angle must be at most 360 degrees"));
    }
    let gaps = if angle == 360.0 { count } else { count.saturating_sub(1).max(1) };
    let step = angle / f64::from(gaps);
    Ok((1..count).map(|copy| rotation(axis.origin, axis.direction, step * f64::from(copy))).collect())
}

fn check_count(count: u32) -> Result<()> {
    if (1..=MAX_PATTERN_COUNT).contains(&count) {
        return Ok(());
    }
    Err(rejected(format!("the count must be between 1 and {MAX_PATTERN_COUNT}")))
}

/// Repeats what `source` did to its body at each placement.
pub fn repeat(state: &mut PartState, feature: FeatureId, source: FeatureId, placements: &[DAffine3]) -> Result<()> {
    let tool = state.tools.get(&source).cloned();
    let tool = tool.ok_or_else(|| rejected("the feature to repeat does not exist at this point"))?;
    if placements.is_empty() {
        return Ok(());
    }
    let mut copies = Vec::new();
    for (number, placement) in (1..).zip(placements) {
        for solid in &tool.solids {
            copies.push(copy(solid, placement, &format!("{feature}/copy/{number}"))?);
        }
    }
    combine::apply(state, feature, &copies, tool.operation)?;
    Ok(())
}

fn copy(solid: &NamedShape, placement: &DAffine3, prefix: &str) -> Result<NamedShape> {
    let built = transformed(&solid.shape, &rows(placement)).attempt("the feature could not be repeated")?;
    let name = |origin: &Origin| kept_name(origin, &[solid]).map(|name| format!("{prefix}/{name}"));
    Ok(NamedShape::new(built, prefix, name).map_err(Rejection::from)?)
}
