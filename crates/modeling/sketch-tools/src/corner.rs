//! Rounds and bevels corners.

use std::collections::BTreeSet;

use allsmith_doc_model::{ConstraintRule, EntityId, Point2};
use allsmith_sketch_outline::{SAME_POINT, Segment, SegmentKind};

use crate::{
    ToolError,
    draft::Draft,
    error::invalid,
    largest_fit,
    plane::{cross, distance, is_corner, moved, way},
    shapes::length,
    track::{Track, position, reversed},
};

/// A curve that ends in the corner.
struct Side {
    curve: EntityId,
    end: EntityId,
    /// Running away from the corner.
    away: Segment,
}

pub fn round(draft: &mut Draft, point: EntityId, radius: f64) -> Result<(), ToolError> {
    length("radius", radius)?;
    let sides = corner(draft, point)?;
    let away = [&sides[0].away, &sides[1].away];
    let Some((center, touching)) = rounding(away, radius) else {
        return Err(ToolError::TooLarge {
            at_most: largest_fit(0.0, radius, |radius| rounding(away, radius).is_some()),
        });
    };
    let [first, last] = shorten(draft, &sides, touching);
    let is_ahead = cross(way(center, touching[0]), way(center, touching[1])) > 0.0;
    let center = draft.point(center);
    let arc = if is_ahead { draft.arc(center, first, last) } else { draft.arc(center, last, first) };
    for side in &sides {
        draft.rule(ConstraintRule::Tangent { a: side.curve, b: arc });
    }
    draft.rule(ConstraintRule::Radius { curve: arc, value: radius });
    Ok(())
}

pub fn bevel(draft: &mut Draft, point: EntityId, size: f64) -> Result<(), ToolError> {
    length("size", size)?;
    let sides = corner(draft, point)?;
    let cuts = |size: f64| Some([cut(&sides[0].away, size)?, cut(&sides[1].away, size)?]);
    let Some(places) = cuts(size) else {
        return Err(ToolError::TooLarge { at_most: largest_fit(0.0, size, |size| cuts(size).is_some()) });
    };
    let ends = shorten(draft, &sides, places);
    draft.line(ends[0], ends[1]);
    for (side, end) in sides.iter().zip(ends) {
        draft.rule(ConstraintRule::Distance { a: side.end, b: end, value: size });
    }
    Ok(())
}

/// The two curves that end in the corner. Construction lines only count where nothing else is.
fn corner(draft: &Draft, point: EntityId) -> Result<[Side; 2], ToolError> {
    if draft.at(point).is_none() {
        return Err(invalid("point", "has to be a point of the sketch"));
    }
    let here = same_place(draft, point);
    let ends_here = |is_construction: bool| -> Vec<Side> {
        let curves = draft.sketch.entities.iter().filter(|entity| entity.construction == is_construction);
        let sides = curves.flat_map(|curve| {
            let ends = draft.ends(curve.id).into_iter().zip([false, true]);
            ends.filter_map(|(end, is_last)| {
                let end = end.filter(|end| here.contains(end))?;
                let segment = draft.segment(curve.id)?;
                Some(Side { curve: curve.id, end, away: if is_last { reversed(&segment) } else { segment } })
            })
        });
        sides.collect()
    };
    let mut sides = ends_here(false);
    if sides.is_empty() {
        sides = ends_here(true);
    }
    let sides: [Side; 2] = sides.try_into().map_err(|_| ToolError::NotACorner)?;
    if !is_corner(sides[0].away.direction(), sides[1].away.direction()) {
        return Err(ToolError::NotACorner);
    }
    if sides.iter().any(|side| draft.follows_edge(side.curve)) {
        return Err(ToolError::FollowsEdge);
    }
    Ok(sides)
}

/// The point and all that rules hold in the same place.
fn same_place(draft: &Draft, point: EntityId) -> BTreeSet<EntityId> {
    let mut here = BTreeSet::from([point]);
    loop {
        let known = here.len();
        for constraint in &draft.sketch.constraints {
            if let ConstraintRule::Coincident { a, b } = constraint.rule
                && (here.contains(&a) || here.contains(&b))
            {
                here.extend([a, b]);
            }
        }
        if here.len() == known {
            return here;
        }
    }
}

/// The centre of the circle that touches both curves in their corner, and where it touches them.
fn rounding(away: [&Segment; 2], radius: f64) -> Option<(Point2, [Point2; 2])> {
    let to_left = radius * cross(away[0].direction(), away[1].direction()).signum();
    let paths = [Track::beside(away[0], to_left)?, Track::beside(away[1], -to_left)?];
    let from_corner = |center: &Point2| distance(*center, away[0].start);
    let centers = paths[0].meet(&paths[1]).into_iter();
    let center = centers.min_by(|a, b| from_corner(a).total_cmp(&from_corner(b)))?;
    let touching = away.map(|curve| Track::of(curve).nearest(center));
    touching
        .iter()
        .zip(away)
        .all(|(place, curve)| is_between_ends(curve, position(curve, *place)))
        .then_some((center, touching))
}

/// The place of a curve that is this far away from its start in a straight line.
fn cut(curve: &Segment, size: f64) -> Option<Point2> {
    let (place, along) = match curve.kind {
        SegmentKind::Line => (moved(curve.start, curve.direction(), size), size),
        _ => {
            let turn = 2.0 * (size / (2.0 * curve.radius)).asin();
            let (sin, cos) = (if curve.clockwise { -turn } else { turn }).sin_cos();
            let [x, y] = way(curve.center, curve.start);
            (moved(curve.center, [x * cos - y * sin, x * sin + y * cos], 1.0), turn * curve.radius)
        }
    };
    is_between_ends(curve, along).then_some(place)
}

fn is_between_ends(curve: &Segment, along: f64) -> bool {
    along > SAME_POINT && along < curve.length() - SAME_POINT
}

/// Lets both curves end in new points. Their old corner stays on both of them, so that distances measured to it hold
/// (A727).
fn shorten(draft: &mut Draft, sides: &[Side; 2], places: [Point2; 2]) -> [EntityId; 2] {
    let ends = places.map(|at| draft.point(at));
    for (side, end) in sides.iter().zip(ends) {
        draft.move_end(side.curve, side.end, end);
        draft.set_construction(side.end);
        draft.hold_on(side.end, side.curve);
    }
    ends
}
