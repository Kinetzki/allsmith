use allsmith_electronics_model::{Area, Point, Region};
use i_overlay::{
    core::{fill_rule::FillRule, overlay::IntOverlayOptions, simplify::Simplify},
    i_float::int::point::IntPoint,
    i_shape::int::{
        path::ContourExtension,
        shape::{IntContour, IntShape},
    },
};

/// What a copper area covers before anything takes a part of it away: as in KiCad, every place that its outline goes
/// around more often than its cut-outs do. Where an outline that crosses itself runs the other way round, that is
/// nothing (A253).
pub fn covered(area: &Area) -> Vec<Region> {
    let outline = running(&area.outline, false);
    let cutouts = area.cutouts.iter().map(|cutout| running(cutout, true));
    let rings: Vec<_> = std::iter::once(outline).chain(cutouts).collect();
    rings.simplify(FillRule::Positive, IntOverlayOptions::ogc()).into_iter().map(region).collect()
}

/// Turned around where the larger part of the ring runs the wrong way. Equal parts count as clockwise, so that of a bow
/// tie the same half is covered as in KiCad, where y points down.
fn running(ring: &[Point], is_clockwise: bool) -> IntContour<i64> {
    let mut contour: IntContour<i64> = ring.iter().map(|corner| IntPoint::new(corner.x, corner.y)).collect();
    if contour.is_clockwise_ordered() != is_clockwise {
        contour.reverse();
    }
    contour
}

fn region(shape: IntShape<i64>) -> Region {
    let points = |contour: IntContour<i64>| contour.into_iter().map(|IntPoint { x, y }| Point::nm(x, y)).collect();
    let mut rings = shape.into_iter().map(points);
    Region { outline: rings.next().unwrap_or_default(), holes: rings.collect() }
}
