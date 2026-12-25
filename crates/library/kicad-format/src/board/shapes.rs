//! Shapes in another place.

use allsmith_electronics_model::{Bounds, Point, Shape};

/// `place` has to keep all distances, because the radius of a circle stays as it is.
pub fn moved(shape: &Shape, place: impl Fn(Point) -> Point) -> Shape {
    let all = |points: &[Point]| points.iter().map(|point| place(*point)).collect();
    match shape {
        Shape::Lines { points } => Shape::Lines { points: all(points) },
        Shape::Polygon { points } => Shape::Polygon { points: all(points) },
        Shape::Rectangle { from, to } => Shape::Rectangle { from: place(*from), to: place(*to) },
        Shape::Circle { center, radius } => Shape::Circle { center: place(*center), radius: *radius },
        Shape::Arc { start, middle, end } => {
            Shape::Arc { start: place(*start), middle: place(*middle), end: place(*end) }
        }
        Shape::Curve { points } => Shape::Curve { points: points.map(place) },
    }
}

/// Without the width of the pen, and for a curve those of the straight pieces that stand for it.
pub fn bounds(shape: &Shape) -> Option<Bounds> {
    match shape {
        Shape::Circle { center, radius } => Some(Bounds { min: *center, max: *center }.grown(radius.nm())),
        Shape::Arc { middle, .. } => Bounds::of(shape.path().into_iter().chain([*middle])),
        _ => Bounds::of(shape.path()),
    }
}
