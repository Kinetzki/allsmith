//! Fills surfaces with holes.

use allsmith_electronics_model::{Point, Region};
use allsmith_flat_scene::Pen;
use i_triangle::{i_overlay::i_float::int::point::IntPoint, int::triangulator::IntTriangulator};

/// Covers no place twice, so the colour may be translucent.
pub fn cover_region(pen: &mut Pen, region: &Region) {
    let ring = |corners: &[Point]| corners.iter().map(|corner| IntPoint::new(corner.x, corner.y)).collect();
    let shape: Vec<Vec<IntPoint<i64>>> = region.rings().map(ring).collect();
    // Puts crossing sides in order first. Without that, the crate reads outside of its memory when they do cross.
    let cut = IntTriangulator::<i64, u32>::default().triangulate_shape(&shape);
    let corners: Vec<[f64; 2]> = cut.points.iter().map(|point| Point::nm(point.x, point.y).mm()).collect();
    pen.surface(&corners, cut.indices.as_chunks().0.iter().copied());
}
