//! Arithmetic in the plane of the sketch.

use allsmith_doc_model::Point2;

/// End points this close are one corner. The solver is exact to about 1e-6 mm.
pub const SAME_POINT: f64 = 1e-5;

pub fn way(from: Point2, to: Point2) -> Point2 {
    [to[0] - from[0], to[1] - from[1]]
}

pub fn length([x, y]: Point2) -> f64 {
    x.hypot(y)
}

pub fn distance(a: Point2, b: Point2) -> f64 {
    length(way(a, b))
}

/// The point that is `by` times `way` away from `from`.
pub fn moved(from: Point2, way: Point2, by: f64) -> Point2 {
    [from[0] + way[0] * by, from[1] + way[1] * by]
}

pub fn dot(a: Point2, b: Point2) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

/// Positive when `b` points to the left of `a`.
pub fn cross(a: Point2, b: Point2) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}
