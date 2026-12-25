//! Polygons as Gerber files can hold them: no line crosses another, and holes are joined with the border.

use allsmith_electronics_model::{Bounds, Length, Patch, Point, Region, Shape};
use i_overlay::{
    core::{
        fill_rule::FillRule,
        overlay::{IntOverlayOptions, Overlay},
        simplify::Simplify,
    },
    i_float::int::{angle::Angle, point::IntPoint},
    i_shape::int::shape::{IntContour, IntShape, IntShapes},
    mesh::int::{
        arc::ArcOptions,
        style::{IntLineJoin, IntOutlineStyle},
    },
};

use crate::cuts::without_holes;

/// 1/64 of a full turn. On a margin of 1 mm it strays by about a micrometre from the round corner.
const LARGEST_TURN: Angle = Angle::from_bits(1 << 26);

/// The borders of a polygon that may cross itself. What it encloses belongs to it, whichever way round it runs.
pub fn contours(corners: &[Point]) -> Vec<Vec<Point>> {
    if corners.len() < 3 {
        return Vec::new();
    }
    united(&path(corners)).into_iter().map(|shape| without_holes(&region(shape))).collect()
}

/// The borders that are left when this much is taken away along the edge of a surface.
pub fn shrunk(surface: &[Patch], by: i64) -> Vec<Vec<Point>> {
    // Only to save time. A margin that is far too large would make every line cross all the others.
    let is_used_up = |bounds: Bounds| bounds.width().min(bounds.height()) / 2 <= by;
    if Bounds::around(surface).is_none_or(is_used_up) {
        return Vec::new();
    }
    // Uniting each piece first makes them all run the same way round. Otherwise two could cancel each other out.
    let pieces: Vec<_> = surface.iter().flat_map(polygons).flat_map(|piece| united(&piece)).collect();
    let round = IntLineJoin::Round(ArcOptions { max_step: LARGEST_TURN, ..ArcOptions::default() });
    let inwards = IntOutlineStyle::new(-by).line_join(round);
    let mut overlay = Overlay::new_custom(0, IntOverlayOptions::ogc(), Default::default());
    overlay.outline(&united(&pieces), &inwards).into_iter().map(|shape| without_holes(&region(shape))).collect()
}

/// The lines between the corners of a patch. Those of a polygon lead back to the first one.
pub fn edges(core: &[Point]) -> impl Iterator<Item = (Point, Point)> {
    let count = if core.len() > 2 { core.len() } else { core.len().saturating_sub(1) };
    core.iter().copied().zip(core.iter().copied().cycle().skip(1)).take(count)
}

fn united<S: Simplify<i64> + ?Sized>(polygons: &S) -> IntShapes<i64> {
    polygons.simplify(FillRule::NonZero, IntOverlayOptions::ogc())
}

fn path(corners: &[Point]) -> IntContour<i64> {
    corners.iter().map(|corner| IntPoint::new(corner.x, corner.y)).collect()
}

/// Polygons that cover a patch together: its inside, a circle at each corner and a rectangle along each edge.
fn polygons(patch: &Patch) -> Vec<IntContour<i64>> {
    let Patch { core, radius } = patch;
    let mut polygons = vec![path(core)];
    if *radius > 0 {
        let circle = |corner: &Point| Shape::Circle { center: *corner, radius: Length::from_nm(*radius) };
        polygons.extend(core.iter().map(|corner| path(&circle(corner).path())));
        polygons.extend(edges(core).map(|(from, to)| {
            let along = to - from;
            let scale = *radius as f64 / from.distance(to).max(1.0);
            let across = |length: i64| (length as f64 * scale).round() as i64;
            let aside = Point::nm(-across(along.y), across(along.x));
            path(&[from - aside, to - aside, to + aside, from + aside])
        }));
    }
    polygons
}

fn region(shape: IntShape<i64>) -> Region {
    let corners = |contour: IntContour<i64>| contour.into_iter().map(|IntPoint { x, y }| Point::nm(x, y)).collect();
    let mut rings = shape.into_iter().map(corners);
    Region { outline: rings.next().unwrap_or_default(), holes: rings.collect() }
}
