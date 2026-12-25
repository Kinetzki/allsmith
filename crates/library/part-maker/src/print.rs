//! What is printed on the board: the edges of the body where no pad is in the way, and a dot at the first pin.

use allsmith_electronics_model::{Bounds, Layer, LayerDrawing, Length, Point, Shape, Side};

const PEN: i64 = 120_000;
/// Outside of the body, so that it can still be seen when the part is on the board.
const OUTSIDE: i64 = 110_000;
/// Between the colour and a pad, because colour on a pad cannot be soldered.
const FROM_PADS: i64 = 200_000;
/// Shorter pieces are left out.
const SHORTEST: i64 = 200_000;
/// Of the dot, half its width.
const DOT: i64 = 150_000;

pub fn around(body: Bounds, pads: &[Bounds], first: Option<usize>) -> Vec<LayerDrawing> {
    let edge = body.grown(OUTSIDE);
    let free = |bounds: &Bounds| bounds.grown(FROM_PADS + PEN / 2);
    let blocked: Vec<Bounds> = pads.iter().map(free).collect();
    let mut lines = Vec::new();
    for y in [edge.min.y, edge.max.y] {
        let ways = blocked.iter().filter(|pad| pad.min.y < y && y < pad.max.y).map(|pad| (pad.min.x, pad.max.x));
        let pieces = left_over((edge.min.x, edge.max.x), ways.collect());
        lines.extend(pieces.into_iter().map(|(from, to)| [Point::nm(from, y), Point::nm(to, y)]));
    }
    for x in [edge.min.x, edge.max.x] {
        let ways = blocked.iter().filter(|pad| pad.min.x < x && x < pad.max.x).map(|pad| (pad.min.y, pad.max.y));
        let pieces = left_over((edge.min.y, edge.max.y), ways.collect());
        lines.extend(pieces.into_iter().map(|(from, to)| [Point::nm(x, from), Point::nm(x, to)]));
    }
    let line = |points: [Point; 2]| drawing(Shape::Lines { points: points.into() }, PEN, false);
    let dot = first.and_then(|first| dot(body, pads, first));
    let dot = dot.map(|center| drawing(Shape::Circle { center, radius: Length::from_nm(DOT) }, 0, true));
    lines.into_iter().map(line).chain(dot).collect()
}

/// What remains of a line without these parts of it.
fn left_over((from, to): (i64, i64), mut ways: Vec<(i64, i64)>) -> Vec<(i64, i64)> {
    ways.sort_unstable();
    let mut pieces = Vec::new();
    let mut start = from;
    for (begin, end) in ways {
        pieces.push((start, begin.min(to)));
        start = start.max(end);
    }
    pieces.push((start, to));
    pieces.retain(|(from, to)| to - from >= SHORTEST);
    pieces
}

/// Beside the first pad, but neither under the body nor on another pad. None if there is no such place.
fn dot(body: Bounds, pads: &[Bounds], first: usize) -> Option<Point> {
    let pad = pads.get(first)?;
    let middle = pad.center();
    let away = |low: i64, high: i64, is_up: bool| if is_up { high + FROM_PADS + DOT } else { low - FROM_PADS - DOT };
    let (is_up, is_right) = (middle.y >= 0, middle.x > 0);
    let above = |is_up| Point::nm(middle.x, away(pad.min.y, pad.max.y, is_up));
    let beside = |is_right| Point::nm(away(pad.min.x, pad.max.x, is_right), middle.y);
    let corner = Point::nm(away(body.min.x, body.max.x, is_right), away(body.min.y, body.max.y, is_up));
    let is_free = |place: &Point| {
        let is_seen = !body.grown(OUTSIDE + PEN + DOT).contains(*place);
        is_seen && pads.iter().all(|pad| !pad.grown(FROM_PADS + DOT - 1).contains(*place))
    };
    [above(is_up), beside(is_right), above(!is_up), beside(!is_right), corner].into_iter().find(is_free)
}

fn drawing(shape: Shape, pen: i64, filled: bool) -> LayerDrawing {
    LayerDrawing { layer: Layer::Print(Side::Front), shape, width: Length::from_nm(pen), filled }
}
