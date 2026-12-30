//! Arithmetic in the plane of the sketch.

use allsmith_doc_model::Point2;

pub use allsmith_sketch_outline::points::{cross, distance, dot, length, moved, way};

/// Whether two directions differ by more than what the solver leaves open. Back is no other direction than forth.
pub fn is_corner(a: Point2, b: Point2) -> bool {
    cross(a, b).abs() > 1e-4
}

pub fn unit(way: Point2) -> Point2 {
    let length = length(way);
    way.map(|part| part / length)
}

/// Turned to the left by a right angle.
pub fn left_of([x, y]: Point2) -> Point2 {
    [-y, x]
}

pub fn towards(degrees: f64) -> Point2 {
    let (y, x) = degrees.to_radians().sin_cos();
    [x, y]
}
