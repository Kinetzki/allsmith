//! Takes pieces of curves away.

use allsmith_doc_model::{ConstraintRule, EntityId, Point2, SketchGeometry};
use allsmith_sketch_outline::{SAME_POINT, Segment, SegmentKind};

use crate::{
    ToolError,
    draft::Draft,
    plane::distance,
    track::{meetings, position},
};

/// A place where another curve crosses.
struct Cut {
    along: f64,
    place: Point2,
    other: EntityId,
}

pub fn trim(draft: &mut Draft, curve: EntityId, at: Point2) -> Result<(), ToolError> {
    let own = draft.segment(curve).ok_or(ToolError::NothingToTrim)?;
    if draft.follows_edge(curve) {
        return Err(ToolError::FollowsEdge);
    }
    let (cuts, click) = (cuts(draft, curve, &own), position(&own, at));
    let [Some(start), Some(end)] = draft.ends(curve) else {
        trim_circle(draft, curve, &cuts, click);
        return Ok(());
    };
    let before = cuts.iter().rfind(|cut| cut.along < click).map(|cut| joint(draft, &cuts, cut));
    let after = cuts.iter().find(|cut| cut.along >= click).map(|cut| joint(draft, &cuts, cut));
    match (before, after) {
        (None, None) => remove(draft, curve),
        (None, Some(new_start)) => shorten(draft, curve, start, new_start),
        (Some(new_end), None) => shorten(draft, curve, end, new_end),
        (Some(new_end), Some(new_start)) => divide(draft, curve, end, new_end, new_start),
    }
    Ok(())
}

/// In the order in which they lie along the curve. Construction lines only cut each other.
fn cuts(draft: &Draft, curve: EntityId, own: &Segment) -> Vec<Cut> {
    let is_construction = draft.entity(curve).is_some_and(|entity| entity.construction);
    let others =
        draft.sketch.entities.iter().filter(|other| other.id != curve && (is_construction || !other.construction));
    let mut cuts = Vec::new();
    for other in others {
        let Some(segment) = draft.segment(other.id) else { continue };
        let places = meetings(own, &segment).into_iter();
        cuts.extend(places.map(|place| Cut { along: position(own, place), place, other: other.id }));
    }
    // Where it ends, a curve only joins the next one.
    let ends = SAME_POINT..own.length() - SAME_POINT;
    cuts.retain(|cut| own.kind == SegmentKind::Circle || ends.contains(&cut.along));
    cuts.sort_by(|a, b| a.along.total_cmp(&b.along));
    cuts
}

/// The point in which the curve ends from now on: the end of a curve that is there already, or a new one on the curve
/// that crosses.
fn joint(draft: &mut Draft, cuts: &[Cut], cut: &Cut) -> EntityId {
    let is_here = |at: Point2| distance(at, cut.place) < 2.0 * SAME_POINT;
    let here = cuts.iter().filter(|other| is_here(other.place));
    let mut ends = here.flat_map(|other| draft.ends(other.other)).flatten();
    if let Some(end) = ends.find(|end| draft.at(*end).is_some_and(is_here)) {
        return end;
    }
    let point = draft.point(cut.place);
    draft.hold_on(point, cut.other);
    point
}

fn shorten(draft: &mut Draft, curve: EntityId, lost: EntityId, end: EntityId) {
    draft.move_end(curve, lost, end);
    if draft.users(lost).next().is_some() {
        draft.hold_on(lost, curve);
    } else {
        draft.remove(lost);
    }
}

/// Leaves two pieces that stay on one line or circle. The first one is the curve as it was known.
fn divide(draft: &mut Draft, curve: EntityId, end: EntityId, new_end: EntityId, new_start: EntityId) {
    let Some(entity) = draft.entity(curve).cloned() else { return };
    draft.move_end(curve, end, new_end);
    let rest = match entity.geometry {
        SketchGeometry::Arc { center, .. } => draft.arc(center, new_start, end),
        _ => draft.line(new_start, end),
    };
    if entity.construction {
        draft.set_construction(rest);
    }
    if draft.is_line(curve) {
        draft.hold_on(new_start, curve);
        draft.hold_on(end, curve);
    } else {
        draft.rule(ConstraintRule::Equal { a: curve, b: rest });
    }
}

/// What is left of a circle is an arc, which takes over its rules. Without two places to cut there is nothing left.
fn trim_circle(draft: &mut Draft, circle: EntityId, cuts: &[Cut], click: f64) {
    let after = cuts.iter().find(|cut| cut.along >= click).or(cuts.first());
    let before = cuts.iter().rfind(|cut| cut.along < click).or(cuts.last());
    let center = draft.entity(circle).and_then(|entity| entity.geometry.points().first().copied());
    let (Some(before), Some(after), Some(center)) = (before, after, center) else { return remove(draft, circle) };
    if distance(before.place, after.place) < 2.0 * SAME_POINT {
        return remove(draft, circle);
    }
    let (start, end) = (joint(draft, cuts, after), joint(draft, cuts, before));
    let arc = draft.arc(center, start, end);
    if draft.entity(circle).is_some_and(|entity| entity.construction) {
        draft.set_construction(arc);
    }
    draft.hand_rules_on(circle, arc);
    draft.remove(circle);
}

fn remove(draft: &mut Draft, curve: EntityId) {
    let points = draft.entity(curve).map(|entity| entity.geometry.points()).unwrap_or_default();
    draft.remove(curve);
    for point in points {
        if draft.users(point).next().is_none() {
            draft.remove(point);
        }
    }
}
