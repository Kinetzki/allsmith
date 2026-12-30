use allsmith_copper_geometry::distance;
use allsmith_electronics_model::{Patch, Point};

/// What misses by less than this is there, in nanometres.
pub const SNAP: f64 = 10.0;
/// Points on the border of a disc that are looked at.
const AROUND: usize = 32;

pub type Line = [Point; 2];

/// How far along the first line, from 0 to 1, the second one crosses or touches it. None for lines side by side.
pub fn crossing([a, b]: Line, [c, d]: Line) -> Option<f64> {
    let (way, other, between) = (b - a, d - c, c - a);
    let whole = turn(way, other);
    if whole == 0 {
        return None;
    }
    let along = turn(between, other) as f64 / whole as f64;
    let across = turn(between, way) as f64 / whole as f64;
    ((0.0..=1.0).contains(&along) && (0.0..=1.0).contains(&across)).then_some(along)
}

/// How far along the line, from 0 to 1, the place lies that is nearest to this point.
pub fn nearest_part([from, to]: Line, point: Point) -> f64 {
    let ([x, y], [px, py]) = (vector(to - from), vector(point - from));
    let square = x * x + y * y;
    if square > 0.0 { ((px * x + py * y) / square).clamp(0.0, 1.0) } else { 0.0 }
}

pub fn point_at([from, to]: Line, part: f64) -> Point {
    let [x, y] = vector(to - from).map(|way| (way * part).round() as i64);
    from + Point::nm(x, y)
}

/// Above zero when the second way leads to the left of the first one.
pub fn turn(way: Point, other: Point) -> i128 {
    i128::from(way.x) * i128::from(other.y) - i128::from(way.y) * i128::from(other.x)
}

pub fn vector(way: Point) -> [f64; 2] {
    [way.x as f64, way.y as f64]
}

/// Whether a disc lies wholly on this copper, as far as points on its border tell.
pub fn is_disc_on(copper: &[Patch], middle: Point, radius: i64) -> bool {
    let border = (0..AROUND).map(|index| {
        let angle = std::f64::consts::TAU * index as f64 / AROUND as f64;
        middle + Point::nm((angle.cos() * radius as f64).round() as i64, (angle.sin() * radius as f64).round() as i64)
    });
    border.chain([middle]).all(|point| is_on(copper, point))
}

pub fn is_on(copper: &[Patch], point: Point) -> bool {
    let dot = Patch::disc(point, 0);
    copper.iter().any(|patch| distance(patch, &dot) == 0.0)
}
