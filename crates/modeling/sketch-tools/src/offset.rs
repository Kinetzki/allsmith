//! Draws an outline or a chain of curves again beside itself.
//!
//! A construction circle around each new corner touches the original on both sides. All of them are equally large, so
//! that the distance is one number, and the copy follows its original.

use allsmith_doc_model::{ConstraintRule, EntityId, Point2, SketchGeometry};
use allsmith_sketch_outline::{Chain, Curve, Loop, Region, SAME_POINT, Segment, SegmentKind, connect};

use crate::{
    ToolError,
    draft::Draft,
    error::invalid,
    largest_fit,
    plane::{distance, dot, is_corner, left_of, moved},
    shapes::length,
    track::{Track, arrival, position},
};

/// What ends in a corner of a chain and what goes on from there. The ends of an open chain have only one of them.
type Corner<'a> = [Option<&'a Curve>; 2];

/// A distance and one that is just larger, compared with how exact the search for it is.
const JUST: f64 = 1e-9;

pub fn offset(draft: &mut Draft, curves: &[EntityId], by: f64, closed: bool) -> Result<(), ToolError> {
    length("distance", by.abs())?;
    let chain = chain(draft, curves)?;
    if closed && chain.is_closed {
        return Err(invalid("closed", "is only for an open chain, this one is closed already"));
    }
    if let [Curve { entity, segment }] = chain.curves[..]
        && segment.kind == SegmentKind::Circle
    {
        return circle(draft, entity, &segment, by);
    }
    // Closed ones run counter-clockwise.
    let to_left = if chain.is_closed { -by } else { by };
    let Beside { chain, places, copies } = beside(chain, to_left)?;
    let corners = corners(&chain);

    let points: Vec<EntityId> = places.iter().map(|at| draft.point(*at)).collect();
    let next = |index: usize| (index + 1) % points.len();
    for (index, copy) in copies.iter().enumerate() {
        draw(draft, copy, points[index], points[next(index)]);
    }
    let guides: Vec<EntityId> = points.iter().map(|point| draft.guide(*point, by.abs())).collect();
    for (corner, guide) in corners.iter().zip(&guides) {
        hold(draft, corner, *guide);
    }
    // Both ends of an arc are at one distance anyway, and in a closed outline the last pair follows from the others.
    let lines = (0..copies.len()).filter(|index| copies[*index].segment.kind == SegmentKind::Line);
    for index in lines.skip(usize::from(chain.is_closed)) {
        draft.rule(ConstraintRule::Equal { a: guides[index], b: guides[next(index)] });
    }
    draft.rule(ConstraintRule::Radius { curve: guides[0], value: by.abs() });

    if closed {
        for (corner, point) in [(&corners[0], points[0]), (&corners[corners.len() - 1], points[points.len() - 1])] {
            if let Some((_, end)) = end_in(draft, corner) {
                draft.line(end, point);
            }
        }
    }
    Ok(())
}

/// A closed outline again at this distance, above 0 outside of it.
pub fn outline_offset(outline: &Loop, by: f64) -> Result<Loop, ToolError> {
    let Loop { curves } = Region::new(outline, &[]).edge;
    if let [Curve { entity, segment }] = curves[..] {
        let segment = Segment::circle(segment.center, larger(&segment, by)?);
        return Ok(Loop { curves: vec![Curve { entity, segment }] });
    }
    Ok(Loop { curves: beside(Chain { curves, is_closed: true }, -by)?.copies })
}

/// A copy next to a chain.
struct Beside {
    /// What the copy has of the original.
    chain: Chain,
    /// Where the corners of the copy lie.
    places: Vec<Point2>,
    /// Each with the entity of its original.
    copies: Vec<Curve>,
}

/// A curve can get shorter on the way there until nothing is left of it, such as a small arc in an inner corner. Then
/// its neighbours meet (A901). The ends of an open chain have to stay.
fn beside(mut chain: Chain, to_left: f64) -> Result<Beside, ToolError> {
    let (mut reached, mut narrow) = (0.0, None);
    loop {
        if let Some(places) = whole(&chain, to_left) {
            let copies = copies(&chain, &places).collect::<Vec<_>>();
            return match around(&chain, &copies).crosses_itself() {
                Some(at) => Err(ToolError::Crosses { at }),
                None => Ok(Beside { chain, places, copies }),
            };
        }
        reached = largest_fit(reached, to_left.abs(), |size| whole(&chain, size.copysign(to_left)).is_some());
        let beyond = (reached + JUST).copysign(to_left);
        let places = places(&chain, beyond);
        let gone: Vec<usize> =
            (0..chain.curves.len()).filter(|index| is_gone(&chain, &places, *index, beyond)).collect();
        let is_end = |index: &usize| !chain.is_closed && (*index == 0 || index + 1 == chain.curves.len());
        if let Some(first) = gone.first() {
            narrow = Some(chain.curves[*first].segment.middle());
        }
        if gone.is_empty() || gone.iter().any(is_end) || gone.len() + 2 > chain.curves.len() {
            let unmet = || places.iter().position(Option::is_none).unwrap_or_default();
            let at = narrow.unwrap_or_else(|| chain.curves[unmet().min(chain.curves.len() - 1)].segment.start);
            return Err(ToolError::TooNarrow { at, at_most: reached });
        }
        let mut index = 0..;
        chain.curves.retain(|_| index.next().is_some_and(|index| !gone.contains(&index)));
    }
}

/// The chosen curves in a row. An open one runs from the first chosen curve on.
fn chain(draft: &Draft, curves: &[EntityId]) -> Result<Chain, ToolError> {
    let mut chosen: Vec<Curve> = Vec::new();
    for entity in curves {
        let segment = draft.segment(*entity).ok_or(ToolError::NotOneChain)?;
        if chosen.iter().all(|curve| curve.entity != *entity) {
            chosen.push(Curve { entity: *entity, segment });
        }
    }
    let mut chains = connect(chosen).map_err(|_| ToolError::NotOneChain)?;
    let (Some(chain), true) = (chains.pop(), chains.is_empty()) else { return Err(ToolError::NotOneChain) };
    if chain.is_closed {
        return Ok(Chain { curves: Region::new(&Loop { curves: chain.curves }, &[]).edge.curves, is_closed: true });
    }
    let is_last = |entity: EntityId| chain.curves.last().is_some_and(|last| last.entity == entity);
    Ok(if chain.curves.len() > 1 && is_last(curves[0]) { chain.reversed() } else { chain })
}

/// In the order of the chain, the first one at its start.
fn corners(chain: &Chain) -> Vec<Corner<'_>> {
    let (curves, count) = (&chain.curves, chain.curves.len());
    if chain.is_closed {
        return (0..count).map(|index| [Some(&curves[(index + count - 1) % count]), Some(&curves[index])]).collect();
    }
    (0..=count).map(|index| [index.checked_sub(1).map(|before| &curves[before]), curves.get(index)]).collect()
}

/// Whether the one does not simply run on into the other, also because something between them is gone.
fn is_sharp(before: &Segment, after: &Segment) -> bool {
    let (arriving, leaving) = (arrival(before), after.direction());
    is_corner(arriving, leaving) || dot(arriving, leaving) < 0.0 || distance(before.end, after.start) > SAME_POINT
}

/// Where the corners of the copy lie, as long as nothing of the chain is gone.
fn whole(chain: &Chain, to_left: f64) -> Option<Vec<Point2>> {
    let places = places(chain, to_left);
    let is_left = |index| !is_gone(chain, &places, index, to_left);
    (0..chain.curves.len()).all(is_left).then(|| places.iter().copied().collect())?
}

/// Where the corners of the copy lie. Nothing where two curves do not meet any longer.
fn places(chain: &Chain, to_left: f64) -> Vec<Option<Point2>> {
    let place = |corner: &Corner| match corner {
        [Some(before), Some(after)] if is_sharp(&before.segment, &after.segment) => {
            let tracks = [before, after].map(|curve| Track::beside(&curve.segment, to_left));
            let [Some(track), Some(other)] = tracks else { return None };
            let away = |place: &Point2| distance(before.segment.end, *place) + distance(after.segment.start, *place);
            track.meet(&other).into_iter().min_by(|a, b| away(a).total_cmp(&away(b)))
        }
        [_, Some(after)] => Some(moved(after.segment.start, left_of(after.segment.direction()), to_left)),
        [before, None] => before.map(|before| moved(before.segment.end, left_of(arrival(&before.segment)), to_left)),
    };
    corners(chain).iter().map(place).collect()
}

/// Whether nothing is left of a curve between its corners.
fn is_gone(chain: &Chain, places: &[Option<Point2>], index: usize, to_left: f64) -> bool {
    let segment = &chain.curves[index].segment;
    let along = |place: Option<Point2>| Some(position(segment, place?));
    let ends = [along(places[index]), along(places[(index + 1) % places.len()])];
    Track::beside(segment, to_left).is_none() || matches!(ends, [Some(from), Some(to)] if from + SAME_POINT >= to)
}

/// The curves of the copy, each with the entity of its original.
fn copies(chain: &Chain, places: &[Point2]) -> impl Iterator<Item = Curve> {
    chain.curves.iter().enumerate().map(|(index, original)| {
        let (start, end) = (places[index], places[(index + 1) % places.len()]);
        let radius =
            if original.segment.kind == SegmentKind::Line { 0.0 } else { distance(original.segment.center, start) };
        Curve { entity: original.entity, segment: Segment { start, end, radius, ..original.segment } }
    })
}

/// What must not cross itself: a closed copy, or an open one together with its original.
fn around(chain: &Chain, copies: &[Curve]) -> Loop {
    if chain.is_closed {
        return Loop { curves: copies.to_vec() };
    }
    let copy = Chain { curves: copies.to_vec(), is_closed: false }.reversed();
    let end = |from: &Chain, to: &Chain| Curve {
        entity: from.curves[0].entity,
        segment: Segment::line(from.end(), to.start()),
    };
    let ends = [end(chain, &copy), end(&copy, chain)];
    let [there, back] = [&chain.curves, &copy.curves];
    Loop { curves: [&there[..], &ends[..1], &back[..], &ends[1..]].concat() }
}

fn draw(draft: &mut Draft, copy: &Curve, start: EntityId, end: EntityId) {
    let Some(original) = draft.entity(copy.entity).cloned() else { return };
    let drawn = match original.geometry {
        SketchGeometry::Arc { center, .. } if copy.segment.clockwise => draft.arc(center, end, start),
        SketchGeometry::Arc { center, .. } => draft.arc(center, start, end),
        _ => draft.line(start, end),
    };
    if original.construction {
        draft.set_construction(drawn);
    }
}

/// Lets the circle around a new corner touch the original. Where that runs on smoothly, both sides touch it in one
/// place, so there it has to go through the old corner instead.
fn hold(draft: &mut Draft, corner: &Corner, guide: EntityId) {
    if let [Some(before), Some(after)] = corner
        && is_sharp(&before.segment, &after.segment)
    {
        draft.rule(ConstraintRule::Tangent { a: before.entity, b: guide });
        draft.rule(ConstraintRule::Tangent { a: after.entity, b: guide });
    } else if let Some((curve, end)) = end_in(draft, corner) {
        draft.rule(ConstraintRule::PointOn { point: end, curve: guide });
        draft.rule(ConstraintRule::Tangent { a: curve, b: guide });
    }
}

/// A curve of the original and its point in a corner.
fn end_in(draft: &Draft, corner: &Corner) -> Option<(EntityId, EntityId)> {
    let (curve, place) = match corner {
        [_, Some(after)] => (after.entity, after.segment.start),
        [before, None] => before.map(|before| (before.entity, before.segment.end))?,
    };
    let is_here = |end: &EntityId| draft.at(*end).is_some_and(|at| distance(at, place) < SAME_POINT);
    Some((curve, draft.ends(curve).into_iter().flatten().find(is_here)?))
}

fn larger(circle: &Segment, by: f64) -> Result<f64, ToolError> {
    let radius = circle.radius + by;
    if radius < SAME_POINT { Err(ToolError::TooLarge { at_most: circle.radius - SAME_POINT }) } else { Ok(radius) }
}

/// A circle has no corner, so the guide stands to the right of its centre.
fn circle(draft: &mut Draft, original: EntityId, segment: &Segment, by: f64) -> Result<(), ToolError> {
    let radius = larger(segment, by)?;
    let Some(entity) = draft.entity(original).cloned() else { return Err(ToolError::NotOneChain) };
    let SketchGeometry::Circle { center, .. } = entity.geometry else { return Err(ToolError::NotOneChain) };
    let copy = draft.add(SketchGeometry::Circle { center, radius });
    if entity.construction {
        draft.set_construction(copy);
    }
    let beside = draft.point(moved(segment.center, [1.0, 0.0], radius));
    let spoke = draft.line(center, beside);
    draft.set_construction(spoke);
    let guide = draft.guide(beside, by.abs());
    draft.rule(ConstraintRule::Horizontal { line: spoke });
    draft.rule(ConstraintRule::PointOn { point: beside, curve: copy });
    draft.rule(ConstraintRule::Tangent { a: original, b: guide });
    draft.rule(ConstraintRule::Radius { curve: guide, value: by.abs() });
    Ok(())
}
