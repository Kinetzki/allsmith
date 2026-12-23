//! Exact area and containment for loops of lines and arcs.

use std::f64::consts::{FRAC_PI_2, TAU};

use allsmith_doc_model::Point2;
use allsmith_occt_bridge::{Segment, SegmentKind};

/// A straight piece of a loop, plus the bulge between it and the arc it stands for.
struct Piece {
    start: Point2,
    end: Point2,
    bulge: Option<Bulge>,
}

struct Bulge {
    center: Point2,
    radius: f64,
    /// Turning angle, positive when counter-clockwise.
    angle: f64,
}

/// Positive for a counter-clockwise loop.
pub fn signed_area<'a>(segments: impl IntoIterator<Item = &'a Segment>) -> f64 {
    let piece_area = |piece: Piece| {
        let under_chord = cross(piece.start, piece.end) / 2.0;
        let cap = piece.bulge.map_or(0.0, |arc| arc.radius * arc.radius * (arc.angle - arc.angle.sin()) / 2.0);
        under_chord + cap
    };
    segments.into_iter().flat_map(pieces).map(piece_area).sum()
}

/// Whether `point` lies inside a closed loop, which it must not lie on.
///
/// Counts crossings of the straight pieces. Each bulge that holds the point flips the answer,
/// because it adds or removes just that area.
pub fn contains<'a>(segments: impl IntoIterator<Item = &'a Segment>, point: Point2) -> bool {
    segments.into_iter().flat_map(pieces).fold(false, |inside, piece| {
        let is_crossed = crosses_ray(piece.start, piece.end, point);
        let is_in_bulge = piece.bulge.is_some_and(|arc| {
            let from_center = [point[0] - arc.center[0], point[1] - arc.center[1]];
            let side = cross(sub(piece.end, piece.start), sub(point, piece.start));
            from_center[0].hypot(from_center[1]) < arc.radius && side * arc.angle < 0.0
        });
        inside ^ is_crossed ^ is_in_bulge
    })
}

/// Whether a ray from `point` towards +X crosses the piece from `a` to `b`.
fn crosses_ray(a: Point2, b: Point2, point: Point2) -> bool {
    if (a[1] > point[1]) == (b[1] > point[1]) {
        return false;
    }
    let at = a[0] + (point[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
    at > point[0]
}

/// Splits arcs into pieces of at most a quarter turn, so a bulge never holds its centre.
fn pieces(segment: &Segment) -> Vec<Piece> {
    if segment.kind == SegmentKind::Line {
        return vec![Piece { start: segment.start, end: segment.end, bulge: None }];
    }
    let Segment { center, radius, start, end, .. } = *segment;
    let angle_of = |p: Point2| (p[1] - center[1]).atan2(p[0] - center[0]);
    let from = angle_of(start);
    let turn = match (segment.kind, segment.clockwise) {
        (SegmentKind::Circle, false) => TAU,
        (SegmentKind::Circle, true) => -TAU,
        (_, false) => (angle_of(end) - from).rem_euclid(TAU),
        (_, true) => -(from - angle_of(end)).rem_euclid(TAU),
    };
    let count = (turn.abs() / FRAC_PI_2).ceil().max(1.0);
    let at = |step: f64| {
        let (sin, cos) = (from + turn * step / count).sin_cos();
        [center[0] + radius * cos, center[1] + radius * sin]
    };
    (0..count as u32)
        .map(|step| Piece {
            start: if step == 0 { start } else { at(f64::from(step)) },
            end: if f64::from(step) + 1.0 == count { end } else { at(f64::from(step) + 1.0) },
            bulge: Some(Bulge { center, radius, angle: turn / count }),
        })
        .collect()
}

fn sub(a: Point2, b: Point2) -> Point2 {
    [a[0] - b[0], a[1] - b[1]]
}

fn cross(a: Point2, b: Point2) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}
