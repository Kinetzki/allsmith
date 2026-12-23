//! A path to sweep along. It has to start where the profile stands.

use allsmith_doc_model::{EntityId, Point2, Sketch};
use allsmith_occt_bridge::{Segment, SegmentKind};

use super::{
    SAME_POINT, SketchError,
    chains::{self, Chain},
    curves, distance,
};

/// A path that leaves the profile's plane more slowly than this runs along it.
const FLAT: f64 = 1e-6;

/// The curves in the order and direction the profile follows them, with the sketch entity of
/// each. A closed path that starts within a curve has the rest of that curve at its end.
#[derive(Debug, Clone, PartialEq)]
pub struct Path {
    pub segments: Vec<Segment>,
    pub entities: Vec<EntityId>,
}

/// The sketch's curves as one line that starts on the profile's plane and leads out of it. Where
/// there is a choice it starts next to the profile.
///
/// `height` is how far a point lies above the plane.
pub fn path(
    sketch: &Sketch,
    height: impl Fn(Point2) -> f64,
    distance_to_profile: impl Fn(Point2) -> f64,
) -> Result<Path, SketchError> {
    let mut chains = chains::connect(curves::of(sketch)?)?;
    let (Some(chain), true) = (chains.pop(), chains.is_empty()) else { return Err(SketchError::BrokenPath) };
    let steepness = |way: &Chain| {
        let direction = curves::direction(&way.curves[0].segment);
        (height(direction) - height([0.0; 2])).abs()
    };
    let ways: Vec<Chain> = ways(&chain, &height).into_iter().filter(|way| steepness(way) > FLAT).collect();
    let nearest = ways.iter().map(|way| distance_to_profile(way.start())).fold(f64::INFINITY, f64::min);
    // At a corner both directions start at one point, up to the gap the solver leaves.
    let is_nearest = |way: &Chain| distance_to_profile(way.start()) <= nearest + SAME_POINT;
    let best = ways.into_iter().filter(is_nearest).min_by(|a, b| steepness(b).total_cmp(&steepness(a)));
    let best = best.ok_or_else(|| why_no_start(&chain, &height))?;
    let (segments, entities) = best.curves.into_iter().map(|curve| (curve.segment, curve.entity)).unzip();
    Ok(Path { segments, entities })
}

/// Every way to walk the whole chain from a point on the plane.
fn ways(chain: &Chain, height: &impl Fn(Point2) -> f64) -> Vec<Chain> {
    let corners = if chain.is_closed { chain.curves.len() } else { 1 };
    let both = [chain.clone(), chain.reversed()];
    let from_corners = both.iter().flat_map(|way| (0..corners).map(|first| way.starting_with(first)));
    let mut ways: Vec<Chain> = from_corners.filter(|way| height(way.start()).abs() <= SAME_POINT).collect();
    if chain.is_closed {
        for (index, curve) in chain.curves.iter().enumerate() {
            ways.extend(crossings(&curve.segment, height).into_iter().map(|at| chain.starting_within(index, at)));
        }
    }
    ways
}

/// Where a curve passes through the plane between its ends.
fn crossings(segment: &Segment, height: &impl Fn(Point2) -> f64) -> Vec<Point2> {
    let Segment { start, end, center, radius, .. } = *segment;
    let points = if segment.kind == SegmentKind::Line {
        let share = height(start) / (height(start) - height(end));
        let at = [0, 1].map(|axis| start[axis] + (end[axis] - start[axis]) * share);
        if share > 0.0 && share < 1.0 { vec![at] } else { vec![] }
    } else {
        let [x, y] = [[1.0, 0.0], [0.0, 1.0]].map(|axis| height(axis) - height([0.0; 2]));
        // No number where the circle does not reach the plane.
        let swing = (-height(center) / (radius * x.hypot(y))).acos();
        let angles = [y.atan2(x) - swing, y.atan2(x) + swing];
        let is_passed = |angle: &f64| angle.is_finite() && curves::passes(segment, *angle);
        angles.into_iter().filter(is_passed).map(|angle| curves::point_at(segment, angle)).collect()
    };
    let is_inside = |at: &Point2| distance(*at, start) > SAME_POINT && distance(*at, end) > SAME_POINT;
    points.into_iter().filter(is_inside).collect()
}

fn why_no_start(chain: &Chain, height: &impl Fn(Point2) -> f64) -> SketchError {
    let gap = if chain.is_closed {
        let (low, high) = curves::range(chain.curves.iter().map(|curve| &curve.segment), height);
        low.max(-high)
    } else {
        height(chain.start()).abs().min(height(chain.end()).abs())
    };
    match (gap > SAME_POINT, chain.is_closed) {
        (false, _) => SketchError::FlatPath,
        (true, false) => SketchError::PathStartsAway { gap },
        (true, true) => SketchError::PathPassesBy { gap },
    }
}
