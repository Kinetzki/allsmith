use std::{collections::BTreeMap, rc::Rc};

use allsmith_doc_model::{BodyId, BodyOperation, FeatureId, limits::MAX_PATTERN_COUNT};
use allsmith_occt_bridge::{Origin, transformed};
use glam::{DAffine3, DVec3};

use super::combine::{self, on_body};
use crate::{
    datum::Axis,
    error::{Attempt, Rejection, Result, positive, rejected},
    named::{NamedShape, kept_name},
    placement::{rotation, rows},
    state::{Body, PartState, Tool},
};

/// Where a copy goes.
pub struct Place {
    /// Part of the names of its faces.
    name: String,
    /// Part of the ids of its bodies. Another count gives this number to no other place.
    number: u32,
    at: DAffine3,
}

impl Place {
    pub fn copy(number: u32, at: DAffine3) -> Self {
        Self { name: number.to_string(), number: number - 1, at }
    }
}

/// Copies along one direction.
pub struct Row {
    step: DVec3,
    count: u32,
}

impl Row {
    pub fn new(axis: Axis, spacing: f64, count: u32) -> Result<Self> {
        positive("the spacing", spacing)?;
        check_count(count)?;
        Ok(Self { step: DVec3::from_array(axis.direction) * spacing, count })
    }
}

/// A row, or as many rows beside each other as `second` counts.
pub fn linear(first: &Row, second: Option<&Row>) -> Result<Vec<Place>> {
    let (across, rows) = second.map_or((DVec3::ZERO, 1), |second| (second.step, second.count));
    check_count(first.count * rows)?;
    let places = (0..rows).flat_map(|row| (0..first.count).map(move |copy| (copy, row)));
    let place = |(copy, row): (u32, u32)| {
        let at = DAffine3::from_translation(first.step * f64::from(copy) + across * f64::from(row));
        if row == 0 {
            return Place::copy(copy, at);
        }
        Place { name: format!("{copy}x{row}"), number: row * MAX_PATTERN_COUNT + copy, at }
    };
    Ok(places.skip(1).map(place).collect())
}

/// Copies fill a full turn without a double at the start. In a part turn the last one stands
/// at `angle`.
pub fn circular(axis: Axis, angle: f64, count: u32) -> Result<Vec<Place>> {
    positive("the angle", angle)?;
    check_count(count)?;
    if angle > 360.0 {
        return Err(rejected("the angle must be at most 360 degrees"));
    }
    let gaps = if angle == 360.0 { count } else { count.saturating_sub(1).max(1) };
    let step = angle / f64::from(gaps);
    let turn = |copy| rotation(axis.origin, axis.direction, step * f64::from(copy));
    Ok((1..count).map(|copy| Place::copy(copy, turn(copy))).collect())
}

fn check_count(count: u32) -> Result<()> {
    if (1..=MAX_PATTERN_COUNT).contains(&count) {
        return Ok(());
    }
    Err(rejected(format!("the count must be between 1 and {MAX_PATTERN_COUNT}")))
}

/// Repeats what the `sources` did at each of the places, in the order of the steps. One that changed a body of another
/// changes the copy of that body at the same place.
pub fn repeat(state: &mut PartState, feature: FeatureId, sources: &[FeatureId], places: &[Place]) -> Result<()> {
    let tools: Vec<_> = state.tools.iter().filter(|(source, _)| sources.contains(source)).cloned().collect();
    if tools.len() < sources.len() {
        return Err(rejected("a feature to repeat does not exist at this point"));
    }
    if places.is_empty() {
        return Ok(());
    }
    let makes_body = |tool: &Tool| tool.operation == BodyOperation::NewBody;
    let bodies_at_place = tools.iter().filter(|(_, tool)| makes_body(tool)).count() as u32;
    let mut copied = BTreeMap::<BodyId, Vec<BodyId>>::new();
    for (source, tool) in &tools {
        let at_places = places.iter().map(|place| copy(tool, place, feature)).collect::<Result<Vec<_>>>()?;
        if makes_body(tool) {
            let first = copied.len() as u32;
            let index = |place: &Place| place.number * bodies_at_place + first;
            let ids: Vec<_> = places.iter().map(|place| BodyId { feature, index: index(place) }).collect();
            for (id, solids) in ids.iter().zip(at_places) {
                state.bodies.extend(solids.into_iter().map(|solid| Body { id: *id, solid }));
            }
            copied.insert(tool.body(*source), ids);
        } else if let Some(bodies) = copied.get(&tool.body(*source)) {
            for (body, solids) in bodies.iter().zip(&at_places) {
                combine::apply(state, feature, solids, on_body(tool.operation, *body))?;
            }
        } else {
            combine::apply(state, feature, &at_places.concat(), tool.operation)?;
        }
    }
    Ok(())
}

fn copy(tool: &Rc<Tool>, place: &Place, feature: FeatureId) -> Result<Vec<NamedShape>> {
    let prefix = format!("{feature}/copy/{}", place.name);
    let what = "the feature could not be repeated";
    tool.solids.iter().map(|solid| placed_copy(solid, &place.at, &prefix, what)).collect()
}

/// The solid at another place. Its faces are called after the old ones, behind `prefix`.
pub fn placed_copy(solid: &NamedShape, at: &DAffine3, prefix: &str, what: &str) -> Result<NamedShape> {
    let built = transformed(&solid.shape, &rows(at)).attempt(what)?;
    let name = |origin: &Origin| kept_name(origin, &[solid]).map(|name| format!("{prefix}/{name}"));
    Ok(NamedShape::new(built, prefix, name).map_err(Rejection::from)?)
}
