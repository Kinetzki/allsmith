//! Closed rings of corners. They do not repeat their first corner at the end.

use std::iter;

use allsmith_electronics_model::{Length, MAX_DEVIATION, Patch, Point, Shape, turn_inside};
use i_triangle::i_overlay::{
    core::{fill_rule::FillRule, overlay::IntOverlayOptions, simplify::Simplify},
    i_float::int::point::IntPoint,
};

/// The corners of a convex ring counterclockwise, without those that lie on a straight edge. Two are left of a ring
/// without an inside. Nothing when the ring is not convex.
pub fn convex(ring: &[Point]) -> Option<Vec<Point>> {
    let mut corners = ring.to_vec();
    corners.dedup();
    while corners.len() > 1 && corners.first() == corners.last() {
        corners.pop();
    }
    let edges: Vec<Point> =
        (0..corners.len()).map(|index| corners[(index + 1) % corners.len()] - corners[index]).collect();
    let mut turns_left = None;
    let mut reversals = 0;
    let mut kept = Vec::with_capacity(corners.len());
    for (index, leaving) in edges.iter().enumerate() {
        let arriving = edges[(index + edges.len() - 1) % edges.len()];
        let (turn, along) = (cross(arriving, *leaving), dot(arriving, *leaving));
        if turn != 0 && *turns_left.get_or_insert(turn > 0) != (turn > 0) {
            return None;
        }
        reversals += usize::from(points_up(arriving) != points_up(*leaving));
        if turn != 0 || along <= 0 {
            kept.push(corners[index]);
        }
    }
    // A ring that goes around more than once changes between up and down more often.
    if reversals > 2 {
        return None;
    }
    if turns_left == Some(false) {
        kept.reverse();
    }
    Some(kept)
}

/// Rings that cover the patch together. They may overlap.
pub fn around(patch: &Patch) -> Vec<Vec<Point>> {
    if patch.radius <= 0 {
        return vec![patch.core.clone()];
    }
    if let Some(corners) = convex(&patch.core) {
        return vec![rounded(&corners, patch.radius)];
    }
    iter::once(patch.core.clone()).chain(rounded_sides(patch)).collect()
}

/// The same with rings that do not cross themselves. They run counterclockwise, and clockwise around holes. Nothing for
/// a patch without an inside.
pub fn outlines(patch: &Patch) -> Vec<Vec<Point>> {
    let is_round = patch.radius > 0;
    match convex(&patch.core) {
        Some(corners) if corners.is_empty() => Vec::new(),
        Some(corners) if is_round => vec![rounded(&corners, patch.radius)],
        Some(corners) if corners.len() > 2 => vec![corners],
        Some(_) => Vec::new(),
        None if is_round => untangled(&patch.core).into_iter().chain(rounded_sides(patch)).collect(),
        None => untangled(&patch.core),
    }
}

fn rounded_sides(patch: &Patch) -> impl Iterator<Item = Vec<Point>> {
    let sides = (0..patch.core.len()).map(|index| [patch.core[index], patch.core[(index + 1) % patch.core.len()]]);
    sides.filter(|[from, to]| from != to).map(|side| rounded(&side, patch.radius))
}

/// Around everything that the ring goes around, in whichever direction.
fn untangled(ring: &[Point]) -> Vec<Vec<Point>> {
    let ring: Vec<IntPoint<i64>> = ring.iter().map(|corner| IntPoint::new(corner.x, corner.y)).collect();
    let shapes = ring.simplify(FillRule::NonZero, IntOverlayOptions::ogc());
    let points = |contour: Vec<IntPoint<i64>>| contour.into_iter().map(|IntPoint { x, y }| Point::nm(x, y)).collect();
    shapes.into_iter().flatten().map(points).collect()
}

/// The edge of what a disc covers while it moves over the inside of a convex ring.
fn rounded(corners: &[Point], radius: i64) -> Vec<Point> {
    if let [center] = corners {
        return Shape::Circle { center: *center, radius: Length::from_nm(radius) }.path();
    }
    let radius = radius as f64;
    let largest_turn = turn_inside(radius, MAX_DEVIATION);
    let mut ring = Vec::new();
    for (index, corner) in corners.iter().enumerate() {
        let arriving = *corner - corners[(index + corners.len() - 1) % corners.len()];
        let leaving = corners[(index + 1) % corners.len()] - *corner;
        let first = (-arriving.x as f64).atan2(arriving.y as f64);
        let turn = (cross(arriving, leaving) as f64).atan2(dot(arriving, leaving) as f64);
        let pieces = (turn / largest_turn).ceil().max(1.0) as u32;
        ring.extend((0..=pieces).map(|piece| {
            let (sin, cos) = (first + turn * f64::from(piece) / f64::from(pieces)).sin_cos();
            *corner + Point::nm((radius * cos).round() as i64, (radius * sin).round() as i64)
        }));
    }
    ring
}

/// Above zero when `b` points to the left of `a`.
fn cross(a: Point, b: Point) -> i128 {
    i128::from(a.x) * i128::from(b.y) - i128::from(a.y) * i128::from(b.x)
}

fn dot(a: Point, b: Point) -> i128 {
    i128::from(a.x) * i128::from(b.x) + i128::from(a.y) * i128::from(b.y)
}

fn points_up(edge: Point) -> bool {
    edge.y > 0 || (edge.y == 0 && edge.x > 0)
}
