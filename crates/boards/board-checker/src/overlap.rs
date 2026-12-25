use allsmith_electronics_model::{Bounds, Point};
use i_overlay::{
    core::{
        fill_rule::FillRule,
        overlay::{IntOverlayOptions, Overlay, ShapeType},
        overlay_rule::OverlayRule,
    },
    i_float::int::point::IntPoint,
    i_shape::int::shape::{IntContour, IntShape},
};
use rstar::{RTree, primitives::Line};

use crate::lines::lines;

/// What surfaces share that cross even more often would neither be found soon nor fit into memory.
const MOST_CROSSINGS: usize = 1_000_000;

/// Something that two surfaces share.
pub struct Overlap {
    /// In nanometres. Of a strip its width, of anything else a little less than at its widest place. Infinite when
    /// the surfaces cross too often to tell.
    pub thickness: f64,
    pub at: Point,
}

/// The thickest part that two surfaces share. To each belongs what lies in an odd number of its rings.
pub fn overlap(a: &[Vec<Point>], b: &[Vec<Point>]) -> Option<Overlap> {
    if let Some(at) = one_crossing_too_many(a, b) {
        return Some(Overlap { thickness: f64::INFINITY, at });
    }
    let mut overlay: Overlay<i64> = Overlay::new_custom(0, IntOverlayOptions::ogc(), Default::default());
    for (rings, kind) in [(a, ShapeType::Subject), (b, ShapeType::Clip)] {
        rings.iter().for_each(|ring| overlay.add_contour(&contour(ring), kind));
    }
    let shared = overlay.overlay(OverlayRule::Intersect, FillRule::EvenOdd);
    shared.iter().filter_map(measured).max_by(|a, b| a.thickness.total_cmp(&b.thickness))
}

/// Sides that only have overlapping bounds count as well, because that is quicker and no less.
fn one_crossing_too_many(a: &[Vec<Point>], b: &[Vec<Point>]) -> Option<Point> {
    let [a, b] = [a, b].map(|rings| {
        let sides = rings.iter().flat_map(|ring| lines(ring));
        RTree::bulk_load(sides.map(|[from, to]| Line::new([from.x, from.y], [to.x, to.y])).collect())
    });
    let (Line { from: [x, y], .. }, _) = a.intersection_candidates_with_other_tree(&b).nth(MOST_CROSSINGS)?;
    Some(Point::nm(*x, *y))
}

fn contour(ring: &[Point]) -> IntContour<i64> {
    ring.iter().map(|corner| IntPoint::new(corner.x, corner.y)).collect()
}

fn measured(shape: &IntShape<i64>) -> Option<Overlap> {
    let rings = shape.iter().map(|ring| ring.iter().map(|corner| Point::nm(corner.x, corner.y)).collect::<Vec<_>>());
    let rings: Vec<_> = rings.collect();
    let around: f64 = rings.iter().flat_map(|ring| lines(ring)).map(|[from, to]| from.distance(to)).sum();
    // Holes run the other way round, so they are taken off.
    let surface = rings.iter().map(|ring| twice_the_area(ring)).sum::<i128>().unsigned_abs() as f64;
    let at = Bounds::of(rings.first()?.iter().copied())?.center();
    (around > 0.0).then_some(Overlap { thickness: surface / around, at })
}

fn twice_the_area(ring: &[Point]) -> i128 {
    lines(ring).map(|[a, b]| i128::from(a.x) * i128::from(b.y) - i128::from(b.x) * i128::from(a.y)).sum()
}
