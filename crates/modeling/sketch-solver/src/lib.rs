//! Solves 2D sketch constraints.
//!
//! The sketch is split into groups that do not influence each other. Each group is translated
//! to equations for `kcl-ezpz`, and every result is checked against the original rules.

mod clusters;
mod conflict;
mod contact;
mod drawn;
mod equations;
mod frame;
mod numeric;
mod rules;
mod violation;

use std::collections::{BTreeMap, BTreeSet};

use allsmith_doc_model::{ConstraintId, EntityId, Point2, Sketch};
use thiserror::Error;

use crate::drawn::Drawn;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct SolvedSketch {
    pub points: BTreeMap<EntityId, Point2>,
    pub circle_radii: BTreeMap<EntityId, f64>,
    /// Points and circles that can still move.
    pub under_constrained: Vec<EntityId>,
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum SketchError {
    #[error("{} sketch constraints contradict each other", constraints.len())]
    Conflict { constraints: Vec<ConstraintId> },
    #[error("the sketch cannot be solved: {reason}")]
    Unsolvable { reason: String },
}

/// Moves the drawn geometry as little as needed to satisfy every constraint. The `placed`
/// points and circles keep their place and size if the constraints allow that.
pub fn solve(sketch: &Sketch, placed: &[EntityId]) -> Result<SolvedSketch, SketchError> {
    let drawn = Drawn::read(sketch)?;
    let rules = contact::use_contact_points(rules::read(sketch, &drawn)?);
    let mut shape = drawn.shape.clone();
    let mut movable = BTreeSet::new();
    let mut conflicts = BTreeSet::new();
    for cluster in clusters::split(&drawn.shape, rules) {
        match numeric::solve(&drawn, &cluster, placed) {
            Ok(solved) => {
                shape.points.extend(solved.shape.points);
                shape.radii.extend(solved.shape.radii);
                movable.extend(solved.movable);
            }
            Err(contradicting) if contradicting.iter().all(|rule| rule.source.is_none()) => {
                return Err(SketchError::Unsolvable { reason: "an arc or circle has no valid shape".into() });
            }
            Err(contradicting) => conflicts.extend(contradicting.iter().filter_map(|rule| rule.source)),
        }
    }
    if !conflicts.is_empty() {
        let in_order = sketch.constraints.iter().map(|constraint| constraint.id).filter(|id| conflicts.contains(id));
        return Err(SketchError::Conflict { constraints: in_order.collect() });
    }
    let is_arc = |id: &EntityId| drawn.rounds.get(id).is_some_and(|round| round.ends.is_some());
    let entities = sketch.entities.iter().map(|entity| entity.id);
    Ok(SolvedSketch {
        under_constrained: entities.filter(|id| movable.contains(id) && !is_arc(id)).collect(),
        circle_radii: shape.radii.into_iter().filter(|(id, _)| !is_arc(id)).collect(),
        points: shape.points,
    })
}
