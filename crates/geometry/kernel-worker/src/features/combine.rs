use std::collections::HashSet;

use allsmith_doc_model::{BodyId, BodyOperation, BooleanOperation, FeatureId, Point3};
use allsmith_occt_bridge::{BooleanKind, EdgeData, OcctError, boolean, unify};

use crate::{
    error::{Attempt, Rejection, Result, rejected},
    named::NamedShape,
    state::{Body, PartState},
};

/// The position of the body to work on: the given one, or else the newest.
pub fn target(state: &PartState, target: Option<BodyId>) -> Result<usize> {
    match target {
        Some(id) => state.body(id),
        None => state.bodies.len().checked_sub(1).ok_or_else(|| rejected("there is no body to change yet")),
    }
}

/// Uses `solids` as the operation says. Returns the operation with its target filled in.
pub fn apply(
    state: &mut PartState,
    feature: FeatureId,
    solids: &[NamedShape],
    operation: BodyOperation,
) -> Result<BodyOperation> {
    let (kind, wanted) = match operation {
        BodyOperation::NewBody => {
            let bodies =
                (0..).zip(solids).map(|(index, solid)| Body { id: BodyId { feature, index }, solid: solid.clone() });
            state.bodies.extend(bodies);
            return Ok(operation);
        }
        BodyOperation::Join { target } => (BooleanKind::Union, target),
        BodyOperation::Cut { target } => (BooleanKind::Cut, target),
        BodyOperation::Intersect { target } => (BooleanKind::Intersect, target),
    };
    let position = target(state, wanted)?;
    let body = &mut state.bodies[position];
    body.solid = combine(&body.solid, solids, kind, feature)?;
    Ok(on_body(operation, body.id))
}

/// The same operation with this body as its target.
pub fn on_body(operation: BodyOperation, body: BodyId) -> BodyOperation {
    let target = Some(body);
    match operation {
        BodyOperation::NewBody => operation,
        BodyOperation::Join { .. } => BodyOperation::Join { target },
        BodyOperation::Cut { .. } => BodyOperation::Cut { target },
        BodyOperation::Intersect { .. } => BodyOperation::Intersect { target },
    }
}

/// Combines whole bodies. The tools are used up.
pub fn bodies(
    state: &mut PartState,
    feature: FeatureId,
    target: BodyId,
    tools: &[BodyId],
    operation: BooleanOperation,
) -> Result<()> {
    if tools.is_empty() || tools.contains(&target) {
        return Err(rejected("a boolean needs other bodies to work with"));
    }
    let solids: Vec<NamedShape> =
        tools.iter().map(|id| Ok(state.bodies[state.body(*id)?].solid.clone())).collect::<Result<_>>()?;
    let kind = match operation {
        BooleanOperation::Union => BooleanKind::Union,
        BooleanOperation::Cut => BooleanKind::Cut,
        BooleanOperation::Intersect => BooleanKind::Intersect,
    };
    let position = state.body(target)?;
    state.bodies[position].solid = combine(&state.bodies[position].solid, &solids, kind, feature)?;
    state.bodies.retain(|body| !tools.contains(&body.id));
    Ok(())
}

pub(super) fn combine(
    body: &NamedShape,
    tools: &[NamedShape],
    kind: BooleanKind,
    feature: FeatureId,
) -> Result<NamedShape> {
    // One call with several tools intersects with their union, but the body must lie in all.
    let steps: Vec<&[NamedShape]> =
        if kind == BooleanKind::Intersect { tools.chunks(1).collect() } else { vec![tools] };
    let mut result = body.clone();
    for step in steps {
        let shapes: Vec<_> = step.iter().map(|tool| tool.shape.clone()).collect();
        let built = boolean(&result.shape, &shapes, kind)
            .attempt("the bodies could not be combined")?
            .ok_or_else(|| rejected("nothing would be left of the body"))?;
        let inputs: Vec<&NamedShape> = std::iter::once(&result).chain(step).collect();
        result = NamedShape::carried(built, &feature.to_string(), &inputs).map_err(Rejection::from)?;
    }
    // A tool that only touches a face leaves its outline there until the pieces are joined.
    let result = tidy(result, feature);
    if kind == BooleanKind::Cut && is_unchanged(body, &result).map_err(Rejection::from)? {
        return Err(rejected("the cut does not touch the body"));
    }
    Ok(result)
}

fn is_unchanged(before: &NamedShape, after: &NamedShape) -> std::result::Result<bool, OcctError> {
    if before.names.len() != after.names.len() {
        return Ok(false);
    }
    let (old, new) = (before.shape.measure()?.volume, after.shape.measure()?.volume);
    Ok((old - new).abs() <= 1e-10 * old)
}

/// Joins the pieces an operation leaves of one face, but only where both carry the same name.
/// Flush faces with different names stay apart: merging them would drop one name, and with it
/// every reference to that face, whenever a dimension happens to make two blocks level.
pub(super) fn tidy(solid: NamedShape, feature: FeatureId) -> NamedShape {
    let unified = || -> std::result::Result<Option<NamedShape>, OcctError> {
        let names = &solid.names;
        let is_split = |sides: &[u32]| sides.len() == 2 && names[sides[0] as usize] == names[sides[1] as usize];
        let edges = solid.shape.edges()?;
        if !edges.iter().any(|edge| edge.smooth && is_split(&edge.sides)) && !have_loose_vertices(&edges) {
            return Ok(None);
        }
        let kept = (0..).zip(&edges).filter(|(_, edge)| edge.smooth && !is_split(&edge.sides)).map(|(index, _)| index);
        let built = unify(&solid.shape, &kept.collect::<Vec<u32>>())?;
        NamedShape::carried(built, &feature.to_string(), &[&solid]).map(Some)
    };
    match unified() {
        Ok(tidied) => tidied.unwrap_or(solid),
        Err(error) => {
            eprintln!("faces of {feature} stay split: {error}");
            solid
        }
    }
}

/// Whether two edges between the same faces meet end to end, where one would do.
fn have_loose_vertices(edges: &[EdgeData]) -> bool {
    let place = |at: Point3| at.map(|value| (value * 1e5).round() as i64);
    let open = edges.iter().filter(|edge| place(edge.start) != place(edge.end));
    let between = |edge: &EdgeData| {
        let mut sides = edge.sides.clone();
        sides.sort_unstable();
        sides
    };
    let mut ends = HashSet::new();
    open.flat_map(|edge| [(between(edge), place(edge.start)), (between(edge), place(edge.end))])
        .any(|end| !ends.insert(end))
}
