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

use crate::{
    drawn::Drawn,
    rules::{Rule, SourcedRule},
};

#[derive(Debug, Clone, PartialEq, Default)]
pub struct SolvedSketch {
    pub points: BTreeMap<EntityId, Point2>,
    pub circle_radii: BTreeMap<EntityId, f64>,
    /// Points and circles that can still move.
    pub under_constrained: Vec<EntityId>,
}

/// Where the points and circles are now that follow edges of the body.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Edges {
    pub points: BTreeMap<EntityId, Point2>,
    pub circle_radii: BTreeMap<EntityId, f64>,
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum SketchError {
    #[error("{}", contradiction(constraints.len(), *with_edges))]
    Conflict {
        constraints: Vec<ConstraintId>,
        /// Whether edges that the sketch follows have a part in it.
        with_edges: bool,
    },
    #[error("the sketch cannot be solved: {reason}")]
    Unsolvable { reason: String },
}

fn contradiction(constraints: usize, with_edges: bool) -> String {
    match (constraints, with_edges) {
        (1, false) => "a sketch constraint cannot be obeyed".to_owned(),
        (1, true) => "a sketch constraint contradicts the edges that the sketch follows".to_owned(),
        (several, false) => format!("{several} sketch constraints contradict each other"),
        (several, true) => {
            format!("{several} sketch constraints contradict each other or the edges that the sketch follows")
        }
    }
}

/// Moves the drawn geometry as little as needed to satisfy every constraint. The `placed`
/// points and circles keep their place and size if the constraints allow that, and what follows an edge does so anyway.
pub fn solve(sketch: &Sketch, placed: &[EntityId]) -> Result<SolvedSketch, SketchError> {
    solve_on_edges(sketch, placed, &Edges::default())
}

/// The same after the body has changed. The sketch still shows the edges where they were, which tells on which side of
/// them everything belongs.
pub fn solve_on_edges(sketch: &Sketch, placed: &[EntityId], edges: &Edges) -> Result<SolvedSketch, SketchError> {
    let drawn = Drawn::read(sketch, edges)?;
    let rules = contact::use_contact_points(rules::read(sketch, &drawn)?);
    let mut shape = drawn.reread(drawn.shape.clone());
    let mut movable = BTreeSet::new();
    let mut conflicts = BTreeSet::new();
    let mut with_edges = false;
    for cluster in clusters::split(&drawn, rules) {
        match numeric::solve(&drawn, &cluster, placed) {
            Ok(solved) => {
                shape.points.extend(solved.shape.points);
                shape.radii.extend(solved.shape.radii);
                movable.extend(solved.movable);
            }
            Err(contradicting) if contradicting.iter().all(|rule| rule.source.is_none()) => {
                return Err(SketchError::Unsolvable { reason: "an arc or circle has no valid shape".into() });
            }
            Err(contradicting) => {
                let is_given = |rule: &SourcedRule| {
                    rule.source.is_none() && matches!(rule.rule, Rule::Fixed(..) | Rule::Radius(..))
                };
                with_edges |= contradicting.iter().any(is_given);
                conflicts.extend(contradicting.iter().filter_map(|rule| rule.source));
            }
        }
    }
    if !conflicts.is_empty() {
        let in_order = sketch.constraints.iter().map(|constraint| constraint.id).filter(|id| conflicts.contains(id));
        return Err(SketchError::Conflict { constraints: in_order.collect(), with_edges });
    }
    let is_arc = |id: &EntityId| drawn.rounds.get(id).is_some_and(|round| round.ends.is_some());
    let entities = sketch.entities.iter().map(|entity| entity.id);
    Ok(SolvedSketch {
        under_constrained: entities.filter(|id| movable.contains(id) && !is_arc(id)).collect(),
        circle_radii: shape.radii.into_iter().filter(|(id, _)| !is_arc(id)).collect(),
        points: shape.points,
    })
}
