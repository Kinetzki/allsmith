//! Whether two footprints on a board are copies of the same one.

use std::collections::HashMap;

use allsmith_electronics_model::{
    Angle, Bounds, Footprint, Keepout, LayerDrawing, LayerText, Pad, PadDrawing, PadShape, Point, Shape, TextPlace,
};

use super::shapes::bounds;

/// KiCad rounds places in a footprint that is turned, once when it turns it and once when it stores it.
const ROUNDING: i64 = 2;
/// The same for angles, in degrees. Ours are kept in millionths.
const ANGLE_ROUNDING: f64 = 3e-6;
/// Side of the squares in which things are looked up by their place.
const CELL: i64 = 1_000;
/// More different things in one such square than any part has. Beyond this, a footprint counts as another one.
const MAX_IN_CELL: usize = 100;
/// How often an outline may come through one corner. Beyond this, it counts as another one.
const MAX_VISITS: usize = 10;

/// Every copy on a board has its own places for reference and value, and its own marks. They do not count here, and
/// neither do names. The order means nothing, because KiCad sorts everything by where it lies on the board.
pub fn is_same(a: &Footprint, b: &Footprint) -> bool {
    let corner = |outline: &[Point]| Bounds::of(outline.iter().copied()).map(|bounds| bounds.min);
    a.source == b.source
        && a.description == b.description
        && a.mount == b.mount
        && a.height == b.height
        && a.models == b.models
        && a.net_ties == b.net_ties
        && a.reference_text.layer == b.reference_text.layer
        && a.value_text.layer == b.value_text.layer
        && are_same(&a.pads, &b.pads, |pad| Some(pad.at), is_same_pad)
        && are_same(&a.drawings, &b.drawings, |drawing| Some(bounds(&drawing.shape)?.min), is_same_drawing)
        && are_same(&a.texts, &b.texts, |text| Some(text.place.at), is_same_text)
        && are_same(&a.keepouts, &b.keepouts, |keepout| corner(&keepout.outline), is_same_keepout)
}

pub fn is_same_place(a: &TextPlace, b: &TextPlace) -> bool {
    is_near(&a.at, &b.at) && is_near_angle(a.angle, b.angle) && *a == TextPlace { at: a.at, angle: a.angle, ..*b }
}

/// Whether each of `a` has a counterpart of its own in `b`, which lies at the same place.
fn are_same<T>(a: &[T], b: &[T], place: impl Fn(&T) -> Option<Point>, is_same: impl Fn(&T, &T) -> bool) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let place = |item: &T| place(item).unwrap_or(Point::ORIGIN);
    let mut cells: HashMap<[i64; 2], Vec<&T>> = HashMap::new();
    for item in b {
        cells.entry(cell(place(item), 0, 0)).or_default().push(item);
    }
    a.iter().all(|item| {
        let around = [(-1, -1), (-1, 1), (1, -1), (1, 1)].map(|(x, y)| cell(place(item), x, y));
        around.iter().any(|cell| {
            let Some(others) = cells.get_mut(cell) else { return false };
            let counterpart = others.iter().take(MAX_IN_CELL).position(|other| is_same(item, other));
            counterpart.map(|index| others.swap_remove(index)).is_some()
        })
    })
}

/// The square around a place that is moved by a little more than the rounding in these directions.
fn cell(place: Point, x: i64, y: i64) -> [i64; 2] {
    [place.x + 2 * ROUNDING * x, place.y + 2 * ROUNDING * y].map(|along| along.div_euclid(CELL))
}

fn are_all<T>(a: &[T], b: &[T], is_same: impl Fn(&T, &T) -> bool) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| is_same(a, b))
}

fn is_near(a: &Point, b: &Point) -> bool {
    (a.x - b.x).abs() <= ROUNDING && (a.y - b.y).abs() <= ROUNDING
}

fn is_near_angle(a: Angle, b: Angle) -> bool {
    let between = (a - b).degrees();
    between.min(360.0 - between) < ANGLE_ROUNDING
}

fn is_same_pad(a: &Pad, b: &Pad) -> bool {
    a.number == b.number
        && a.kind == b.kind
        && a.hole == b.hole
        && a.layers == b.layers
        && a.rules == b.rules
        && is_near(&a.at, &b.at)
        && is_near(&a.offset, &b.offset)
        && is_near_angle(a.angle, b.angle)
        && match (&a.shape, &b.shape) {
            (
                PadShape::Custom { base, size, drawings },
                PadShape::Custom { base: other_base, size: other_size, drawings: other_drawings },
            ) => base == other_base && size == other_size && are_all(drawings, other_drawings, is_same_pad_drawing),
            (a, b) => a == b,
        }
}

fn is_same_pad_drawing(a: &PadDrawing, b: &PadDrawing) -> bool {
    a.width == b.width && a.filled == b.filled && is_same_shape(&a.shape, &b.shape)
}

fn is_same_drawing(a: &LayerDrawing, b: &LayerDrawing) -> bool {
    a.layer == b.layer && a.width == b.width && a.filled == b.filled && is_same_shape(&a.shape, &b.shape)
}

fn is_same_text(a: &LayerText, b: &LayerText) -> bool {
    a.layer == b.layer && a.text == b.text && is_same_place(&a.place, &b.place)
}

fn is_same_keepout(a: &Keepout, b: &Keepout) -> bool {
    a.layers == b.layers && a.forbids == b.forbids && is_same_ring(&a.outline, &b.outline)
}

fn is_same_shape(a: &Shape, b: &Shape) -> bool {
    match (a, b) {
        (Shape::Circle { center, radius }, Shape::Circle { center: other_center, radius: other_radius }) => {
            is_near(center, other_center) && (radius.nm() - other_radius.nm()).abs() <= ROUNDING
        }
        (Shape::Lines { points }, Shape::Lines { points: others }) => are_all(points, others, is_near),
        (Shape::Curve { points }, Shape::Curve { points: others }) => are_all(points, others, is_near),
        (
            Shape::Arc { start, middle, end },
            Shape::Arc { start: other_start, middle: other_middle, end: other_end },
        ) => is_near(start, other_start) && is_near(middle, other_middle) && is_near(end, other_end),
        // KiCad makes a polygon of a rectangle that is not turned by quarters.
        (Shape::Polygon { .. } | Shape::Rectangle { .. }, Shape::Polygon { .. } | Shape::Rectangle { .. }) => {
            is_same_ring(&a.path(), &b.path())
        }
        _ => false,
    }
}

/// The corners of an outline that was turned over begin at another one and go around the other way.
fn is_same_ring(a: &[Point], b: &[Point]) -> bool {
    let Some(first) = a.first() else { return b.is_empty() };
    let mut starts = (0..b.len()).filter(|index| is_near(first, &b[*index])).take(MAX_VISITS);
    a.len() == b.len()
        && starts.any(|start| {
            let onwards = b[start..].iter().chain(&b[..start]);
            let backwards = b[..=start].iter().rev().chain(b[start + 1..].iter().rev());
            a.iter().zip(onwards).all(|(a, b)| is_near(a, b)) || a.iter().zip(backwards).all(|(a, b)| is_near(a, b))
        })
}
