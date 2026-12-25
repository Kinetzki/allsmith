//! Turns round shapes into corners. The straight pieces between them never come nearer than the round edge.

use std::f64::consts::{PI, TAU};

use allsmith_electronics_model::{Point, Region};
use i_overlay::{
    core::{fill_rule::FillRule, overlay::IntOverlayOptions, simplify::Simplify},
    i_float::int::point::IntPoint,
    i_shape::int::shape::{IntContour, IntShape},
};

/// How far a straight piece may stray from the round edge, as in KiCad.
pub const DEVIATION: f64 = 5_000.0;

/// Adds contours around everything within `radius` of a point, a line or a polygon. They may overlap. All of them
/// run counterclockwise, so that none takes away what another one covers.
pub fn around(core: &[Point], radius: i64, into: &mut Vec<IntContour<i64>>) {
    let mut corners = core.to_vec();
    corners.dedup();
    if corners.len() > 1 && corners.first() == corners.last() {
        corners.pop();
    }
    if corners.len() > 2 {
        if twice_the_area(&corners) < 0 {
            corners.reverse();
        }
        if !turns_only_left(&corners) {
            into.extend(path(&corners).simplify(FillRule::NonZero, IntOverlayOptions::ogc()).into_iter().flatten());
            for (from, to) in corners.iter().zip(corners.iter().cycle().skip(1)) {
                into.push(widened(&[*from, *to], radius));
            }
            return;
        }
    }
    into.push(widened(&corners, radius));
}

pub fn counterclockwise(corners: &[Point]) -> IntContour<i64> {
    let mut contour = path(corners);
    if twice_the_area(corners) < 0 {
        contour.reverse();
    }
    contour
}

/// In square nanometres, above zero when the corners run counterclockwise.
pub fn twice_the_area(corners: &[Point]) -> i128 {
    corners.iter().zip(corners.iter().cycle().skip(1)).map(|(a, b)| cross(*a, *b)).sum()
}

pub fn region(shape: IntShape<i64>) -> Region {
    let points = |contour: IntContour<i64>| contour.into_iter().map(|IntPoint { x, y }| Point::nm(x, y)).collect();
    let mut contours = shape.into_iter().map(points);
    Region { outline: contours.next().unwrap_or_default(), holes: contours.collect() }
}

pub fn path(corners: &[Point]) -> IntContour<i64> {
    corners.iter().map(|corner| IntPoint::new(corner.x, corner.y)).collect()
}

pub fn cross(a: Point, b: Point) -> i128 {
    i128::from(a.x) * i128::from(b.y) - i128::from(a.y) * i128::from(b.x)
}

fn turns_only_left(corners: &[Point]) -> bool {
    let next = |skipped: usize| corners.iter().cycle().skip(skipped);
    corners.iter().zip(next(1)).zip(next(2)).all(|((a, b), c)| cross(*b - *a, *c - *b) >= 0)
}

/// A point, a line or a polygon that turns only left, with rounded corners `radius` further out.
fn widened(corners: &[Point], radius: i64) -> IntContour<i64> {
    let mut contour = Vec::new();
    if let [center] = corners {
        arc(*center, radius as f64, 0.0, TAU, &mut contour);
        return contour;
    }
    let count = corners.len();
    let direction = |index: usize| {
        let way = corners[(index + 1) % count] - corners[index % count];
        (way.y as f64).atan2(way.x as f64)
    };
    for (index, corner) in corners.iter().enumerate() {
        let (before, after) = (direction(index + count - 1), direction(index));
        let turn = (after - before).rem_euclid(TAU);
        // Straight on, a rounding error can look like a full turn.
        let turn = if turn > PI + 1e-6 { 0.0 } else { turn };
        arc(*corner, radius as f64, before - PI / 2.0, turn, &mut contour);
    }
    contour
}

/// Corners of an arc, outside of it by at most `DEVIATION`.
fn arc(center: Point, radius: f64, from: f64, turn: f64, into: &mut IntContour<i64>) {
    if radius < 1.0 {
        into.push(IntPoint::new(center.x, center.y));
        return;
    }
    // Half of the angle over which a straight piece that touches the circle in its middle strays that far.
    let half = (radius / (radius + DEVIATION)).acos();
    let pieces = (turn / half / 2.0).ceil().max(1.0);
    let half = turn / pieces / 2.0;
    let mut put = |angle: f64, distance: f64| {
        let (sin, cos) = angle.sin_cos();
        let aside = [distance * cos, distance * sin].map(|value| value.round() as i64);
        into.push(IntPoint::new(center.x + aside[0], center.y + aside[1]));
    };
    let is_open = turn < TAU - 1e-9;
    if is_open {
        put(from, radius);
    }
    for piece in 0..pieces as u32 {
        put(from + half * f64::from(2 * piece + 1), radius / half.cos());
    }
    if is_open {
        put(from + turn, radius);
    }
}
