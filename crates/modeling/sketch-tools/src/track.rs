//! Where curves lie beside and across one another, exact for lines and arcs.

use std::f64::consts::TAU;

use allsmith_doc_model::Point2;
use allsmith_sketch_outline::{SAME_POINT, Segment, SegmentKind};

use crate::plane::{cross, distance, dot, left_of, length, moved, unit, way};

/// The endless line or the whole circle on which a curve lies.
#[derive(Debug, Clone, Copy)]
pub enum Track {
    Line { at: Point2, along: Point2 },
    Circle { center: Point2, radius: f64 },
}

impl Track {
    pub fn of(curve: &Segment) -> Self {
        match curve.kind {
            SegmentKind::Line => Self::Line { at: curve.start, along: curve.direction() },
            _ => Self::Circle { center: curve.center, radius: curve.radius },
        }
    }

    /// Everything at this distance to the left of a curve. Nothing, when a circle would vanish.
    pub fn beside(curve: &Segment, to_left: f64) -> Option<Self> {
        match Self::of(curve) {
            Self::Line { at, along } => Some(Self::Line { at: moved(at, left_of(along), to_left), along }),
            Self::Circle { center, radius } => {
                let radius = if curve.clockwise { radius + to_left } else { radius - to_left };
                (radius > SAME_POINT).then_some(Self::Circle { center, radius })
            }
        }
    }

    pub fn nearest(&self, place: Point2) -> Point2 {
        match *self {
            Self::Line { at, along } => moved(at, along, dot(way(at, place), along)),
            Self::Circle { center, radius } => moved(center, unit(way(center, place)), radius),
        }
    }

    /// Where both meet. Touching gives one place, or two that are the same.
    pub fn meet(&self, other: &Self) -> Vec<Point2> {
        match (*self, *other) {
            (Self::Line { at, along }, Self::Line { at: other, along: across }) => {
                let turn = cross(along, across);
                let is_parallel = turn.abs() < 1e-12;
                if is_parallel { vec![] } else { vec![moved(at, along, cross(way(at, other), across) / turn)] }
            }
            (Self::Line { at, along }, Self::Circle { center, radius })
            | (Self::Circle { center, radius }, Self::Line { at, along }) => {
                let foot = moved(at, along, dot(way(at, center), along));
                on_both_sides(foot, along, radius, distance(foot, center))
            }
            (Self::Circle { center, radius }, Self::Circle { center: other, radius: other_radius }) => {
                let between = way(center, other);
                let apart = length(between);
                if apart < SAME_POINT {
                    return vec![];
                }
                let ahead = (apart + (radius - other_radius) * (radius + other_radius) / apart) / 2.0;
                let along = unit(between);
                on_both_sides(moved(center, along, ahead), left_of(along), radius, ahead.abs())
            }
        }
    }
}

/// The two places on a circle that lie to both sides of `foot`, which is `away` from the centre.
fn on_both_sides(foot: Point2, along: Point2, radius: f64, away: f64) -> Vec<Point2> {
    if away > radius + SAME_POINT {
        return vec![];
    }
    let half = ((radius - away) * (radius + away)).max(0.0).sqrt();
    vec![moved(foot, along, half), moved(foot, along, -half)]
}

/// How far along a curve the place lies, in millimetres from its start. A little below 0 or above its length for a
/// place just outside of its ends.
pub fn position(curve: &Segment, place: Point2) -> f64 {
    if curve.kind == SegmentKind::Line {
        return dot(way(curve.start, place), curve.direction());
    }
    let (from, to) = (way(curve.center, curve.start), way(curve.center, place));
    let turn = cross(from, to).atan2(dot(from, to));
    let along = (if curve.clockwise { -turn } else { turn }).rem_euclid(TAU) * curve.radius;
    let around = TAU * curve.radius;
    let is_before_start = around - along < along - curve.length();
    if is_before_start { along - around } else { along }
}

pub fn lies_on(curve: &Segment, place: Point2) -> bool {
    let on_track = Track::of(curve).nearest(place);
    let along = position(curve, on_track);
    let is_between = curve.kind == SegmentKind::Circle || (0.0..=curve.length()).contains(&along);
    let nearest = match is_between {
        true => on_track,
        false if distance(curve.start, place) < distance(curve.end, place) => curve.start,
        false => curve.end,
    };
    distance(nearest, place) < SAME_POINT
}

/// Every place where two curves cross or touch. For curves that run along each other, the ends of that stretch.
pub fn meetings(a: &Segment, b: &Segment) -> Vec<Point2> {
    let ends = |curve: &Segment| match curve.kind {
        SegmentKind::Circle => vec![],
        _ => vec![curve.start, curve.end],
    };
    let mut found: Vec<Point2> = Vec::new();
    // Ends come first, so that a joint is met exactly in its corner.
    for place in [ends(a), ends(b), Track::of(a).meet(&Track::of(b))].concat() {
        let is_new = found.iter().all(|known| distance(*known, place) > 2.0 * SAME_POINT);
        if is_new && lies_on(a, place) && lies_on(b, place) {
            found.push(place);
        }
    }
    found
}

pub fn reversed(curve: &Segment) -> Segment {
    Segment { start: curve.end, end: curve.start, clockwise: !curve.clockwise, ..*curve }
}

/// The unit vector along which the curve arrives at its end.
pub fn arrival(curve: &Segment) -> Point2 {
    reversed(curve).direction().map(|part| -part)
}
