//! Puts drawn pieces together to closed rings.

use std::collections::BTreeMap;

use allsmith_electronics_model::{Length, Point, Shape, limits::MAX_DISTANCE};
use allsmith_sketch_outline::{Curve, Loop, SAME_POINT, Segment, SegmentKind};

use super::piece::Piece;

/// Ends that are this near belong together (A177).
const GAP: i64 = 10_000;

/// A closed line around something.
#[derive(Debug, Clone, PartialEq)]
pub struct Ring {
    /// Without repeating the first point.
    pub path: Vec<Point>,
    pub curves: Loop,
}

impl Ring {
    /// `None` when it reaches further from the origin than a board may.
    pub fn of_sketch(line: &Loop) -> Option<Self> {
        let pieces: Option<Vec<_>> = line.curves.iter().map(|curve| flat(&curve.segment)).collect();
        let mut path = pieces?.concat();
        path.dedup();
        let limit = MAX_DISTANCE.nm();
        let is_near = path.iter().all(|point| point.x.abs() <= limit && point.y.abs() <= limit);
        is_near.then(|| Self { path, curves: line.clone() })
    }
}

/// Straight pieces without the end, where the next curve starts. `None` far beyond any limit.
fn flat(segment: &Segment) -> Option<Vec<Point>> {
    let point = |at: [f64; 2]| Point::try_from(at).ok();
    let shape = match segment.kind {
        SegmentKind::Line => return Some(vec![point(segment.start)?]),
        SegmentKind::Circle => {
            let radius = Length::try_from(segment.radius).ok()?;
            return Some(Shape::Circle { center: point(segment.center)?, radius }.path());
        }
        SegmentKind::Arc => {
            Shape::Arc { start: point(segment.start)?, middle: point(segment.middle())?, end: point(segment.end)? }
        }
    };
    let mut path = shape.path();
    path.pop();
    Some(path)
}

/// Goes from end to end until all are closed. Fails with a place where a piece ends and none goes on.
pub fn joined(pieces: Vec<Piece>) -> Result<Vec<Ring>, Point> {
    let (closed, open): (Vec<_>, Vec<_>) = pieces.into_iter().partition(|piece| piece.is_closed);
    let mut rings: Vec<Ring> = closed.into_iter().map(ring).collect();

    let is_more_than_a_dot = |piece: &Piece| piece.path.iter().any(|point| !is_near(piece.start(), *point));
    let mut left: Vec<Option<Piece>> = open.into_iter().filter(is_more_than_a_dot).map(Some).collect();
    let mut by_place: BTreeMap<[i64; 2], Vec<usize>> = BTreeMap::new();
    for (index, piece) in left.iter().flatten().enumerate() {
        for end in [piece.start(), piece.end()] {
            by_place.entry(cell(end)).or_default().push(index);
        }
    }
    for start in 0..left.len() {
        let Some(mut whole) = left[start].take() else { continue };
        while whole.path.len() < 3 || !is_near(whole.start(), whole.end()) {
            let end = whole.end();
            let distance = |index: &usize| {
                let piece = left[*index].as_ref()?;
                let nearer = end.distance(piece.start()).min(end.distance(piece.end()));
                (nearer <= GAP as f64).then_some(nearer)
            };
            let candidates = around(cell(end)).filter_map(|cell| by_place.get(&cell)).flatten().copied();
            let near = candidates.filter_map(|index| Some((index, distance(&index)?)));
            let (next, _) = near.min_by(|(_, a), (_, b)| a.total_cmp(b)).ok_or(end)?;
            let next = left[next].take().ok_or(end)?;
            let is_backwards = end.distance(next.end()) < end.distance(next.start());
            append(&mut whole, if is_backwards { next.reversed() } else { next });
        }
        whole.path.pop();
        rings.push(ring(whole));
    }
    Ok(rings)
}

fn append(whole: &mut Piece, next: Piece) {
    let is_repeated = next.start() == whole.end();
    whole.path.extend(next.path.into_iter().skip(usize::from(is_repeated)));
    whole.curves.extend(next.curves);
}

fn ring(piece: Piece) -> Ring {
    Ring { path: piece.path, curves: Loop { curves: meeting(piece.curves) } }
}

/// Lets each curve start exactly where the one before it ends, because the edge of a solid body has no gaps.
fn meeting(mut curves: Vec<Curve>) -> Vec<Curve> {
    let ends: Vec<_> = curves.iter().map(|curve| curve.segment.end).collect();
    for (curve, before) in curves.iter_mut().zip(ends.iter().cycle().skip(ends.len().saturating_sub(1))) {
        let segment = &mut curve.segment;
        *segment = match segment.kind {
            SegmentKind::Line => Segment::line(*before, segment.end),
            SegmentKind::Arc => Segment::through(*before, segment.middle(), segment.end),
            SegmentKind::Circle => *segment,
        };
    }
    curves.retain(|Curve { segment, .. }| segment.kind == SegmentKind::Circle || segment.length() >= SAME_POINT);
    curves
}

fn is_near(a: Point, b: Point) -> bool {
    a.distance(b) <= GAP as f64
}

fn cell(point: Point) -> [i64; 2] {
    [point.x.div_euclid(GAP), point.y.div_euclid(GAP)]
}

fn around([x, y]: [i64; 2]) -> impl Iterator<Item = [i64; 2]> {
    (-1..=1).flat_map(move |dx| (-1..=1).map(move |dy| [x + dx, y + dy]))
}
