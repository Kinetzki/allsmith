//! Turns copper into shapes that the router takes as they are. What has a dent it would cut into pieces by itself, and
//! it gives up on polygons that cross themselves.

use std::{
    f64::consts::{FRAC_PI_2, TAU},
    fmt::{Display, Write},
};

use allsmith_electronics_model::{MAX_DEVIATION, Patch, Point, turn_outside};
use i_triangle::{i_overlay::i_shape::int::shape::IntShapes, int::triangulatable::IntTriangulatable};

use crate::{
    grid::{At, STEP, Spot, Um, spot, steps_up},
    regions::{region, twice_the_area},
};

/// By how much a round edge may lie too far outside, in steps.
const DEVIATION: f64 = MAX_DEVIATION / STEP as f64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Surface {
    Circle {
        at: Spot,
        diameter: i64,
    },
    /// With round ends.
    Line {
        ends: [Spot; 2],
        width: i64,
    },
    /// Counterclockwise and without a dent.
    Polygon(Vec<Spot>),
}

/// The copper of a patch, seen from this point. Nothing when it is thinner than a step.
pub fn surfaces(patch: &Patch, from: Point) -> Vec<Surface> {
    let core: Vec<Spot> = patch.core.iter().map(|corner| spot(*corner, from)).collect();
    let tight = hull(&core);
    let thickness = steps_up(2 * patch.radius);
    match *tight.as_slice() {
        [at] if thickness > 0 => vec![Surface::Circle { at, diameter: thickness }],
        [from, to] if thickness > 0 => vec![Surface::Line { ends: [from, to], width: thickness }],
        [] | [_] | [_, _] => Vec::new(),
        _ => {
            let has_dent = twice_the_area(&tight) != twice_the_area(&core).abs();
            let pieces = if has_dent { pieces(&region(&patch.core, &[], from)) } else { vec![tight] };
            let radius = patch.radius as f64 / STEP as f64;
            pieces.iter().map(|piece| Surface::Polygon(widened(piece, radius))).collect()
        }
    }
}

/// Polygons without a dent that together cover a region.
pub fn pieces(region: &IntShapes<i64>) -> Vec<Vec<Spot>> {
    region.triangulate().into_delaunay().to_convex_polygons()
}

/// A place that the copper of a patch covers.
pub fn place_in(patch: &Patch) -> Option<Point> {
    let first = *patch.core.first()?;
    match surfaces(patch, first).first()? {
        Surface::Circle { .. } | Surface::Line { .. } => Some(first),
        Surface::Polygon(corners) => {
            let count = i64::try_from(corners.len()).ok()?;
            let [x, y] = corners.iter().fold([0, 0], |[x, y], corner| [x + corner.x, y + corner.y]);
            Some(first + Point::nm(x / count * STEP, y / count * STEP))
        }
    }
}

impl Surface {
    /// The same as a circle or a polygon. As an obstacle, the router would take a line for the octagon around it.
    pub fn without_line(self) -> Self {
        match self {
            Self::Line { ends, width } => Self::Polygon(widened(&ends, width as f64 / 2.0)),
            other => other,
        }
    }

    pub fn on(&self, layer: impl Display) -> String {
        match self {
            Self::Circle { at, diameter } => format!("circle {layer} {} {}", Um(*diameter), At(*at)),
            Self::Line { ends: [from, to], width } => {
                format!("path {layer} {} {} {}", Um(*width), At(*from), At(*to))
            }
            Self::Polygon(corners) => polygon(corners, layer),
        }
    }
}

pub fn polygon(corners: &[Spot], layer: impl Display) -> String {
    let mut text = format!("polygon {layer} 0");
    for corner in corners {
        let _ = write!(text, " {}", At(*corner));
    }
    text
}

/// The tightest polygon without a dent around all points, counterclockwise. Fewer than three corners when all of them
/// lie on a line.
fn hull(points: &[Spot]) -> Vec<Spot> {
    let mut sorted = points.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    if sorted.len() < 3 {
        return sorted;
    }
    let mut corners = lower_side(sorted.iter());
    corners.extend(lower_side(sorted.iter().rev()));
    corners
}

/// Without its last corner, where the other side begins.
fn lower_side<'a>(points: impl Iterator<Item = &'a Spot>) -> Vec<Spot> {
    let mut side: Vec<Spot> = Vec::new();
    for point in points {
        while let [.., before, last] = side.as_slice()
            && (last.x - before.x) * (point.y - last.y) <= (last.y - before.y) * (point.x - last.x)
        {
            side.pop();
        }
        side.push(*point);
    }
    side.pop();
    side
}

/// Everything within a radius of a line or of a polygon without a dent. The straight pieces of a round corner touch it
/// from outside.
fn widened(corners: &[Spot], radius: f64) -> Vec<Spot> {
    if radius <= 0.0 {
        return corners.to_vec();
    }
    let widest = turn_outside(radius, DEVIATION);
    let count = corners.len();
    let way = |index: usize| {
        let (from, to) = (corners[index % count], corners[(index + 1) % count]);
        ((to.y - from.y) as f64).atan2((to.x - from.x) as f64)
    };
    let mut edge = Vec::new();
    for (index, corner) in corners.iter().enumerate() {
        let before = way(index + count - 1);
        let turn = (way(index) - before).rem_euclid(TAU);
        let parts = (turn / widest).ceil().max(1.0);
        let half = turn / parts / 2.0;
        let mut put = |angle: f64, distance: f64| {
            let (sin, cos) = (before - FRAC_PI_2 + angle).sin_cos();
            let [x, y] = [distance * cos, distance * sin].map(|aside| aside.round() as i64);
            edge.push(Spot::new(corner.x + x, corner.y + y));
        };
        put(0.0, radius);
        for part in 0..parts as u32 {
            put(half * f64::from(2 * part + 1), radius / half.cos());
        }
        put(turn, radius);
    }
    hull(&edge)
}
