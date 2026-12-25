use allsmith_electronics_model::{Bounds, Point};

pub type Line = [Point; 2];

/// The lines of a patch's core or of a closed ring. A single point counts as a line without length.
pub fn lines(core: &[Point]) -> impl Iterator<Item = Line> + Clone {
    let count = if core.len() == 2 { 1 } else { core.len() };
    (0..count).map(|index| [core[index], core[(index + 1) % core.len()]])
}

/// Where two lines cross or touch. Of lines that lie on each other, an end within the other one.
pub fn meeting([a, b]: Line, [c, d]: Line) -> Option<Point> {
    let (of_c, of_d) = (turn([a, b], c), turn([a, b], d));
    let (of_a, of_b) = (turn([c, d], a), turn([c, d], b));
    if of_c.signum() * of_d.signum() < 0 && of_a.signum() * of_b.signum() < 0 {
        return Some(along([a, b], of_a as f64 / (of_a - of_b) as f64));
    }
    let is_on = |line: Line, point: Point| Bounds::of(line).is_some_and(|bounds| bounds.contains(point));
    let ends = [(of_c, [a, b], c), (of_d, [a, b], d), (of_a, [c, d], a), (of_b, [c, d], b)];
    ends.into_iter().find(|(turn, line, end)| *turn == 0 && is_on(*line, *end)).map(|(_, _, end)| end)
}

/// The point at this part of the way, which goes from 0 to 1.
pub fn along([from, to]: Line, part: f64) -> Point {
    let way = to - from;
    from + Point::nm((way.x as f64 * part).round() as i64, (way.y as f64 * part).round() as i64)
}

/// Whether a ray from the point to the right leaves the ring.
pub fn surrounds(ring: &[Point], point: Point) -> bool {
    let is_right_of_point = |[a, b]: &Line| {
        let [lower, upper] = if a.y < b.y { [*a, *b] } else { [*b, *a] };
        lower.y <= point.y && point.y < upper.y && turn([lower, upper], point) > 0
    };
    ring.len() > 2 && lines(ring).filter(is_right_of_point).count() % 2 == 1
}

/// Above zero for a point to the left of the line, zero for one on it or on its way beyond the ends.
fn turn([from, to]: Line, point: Point) -> i128 {
    let (way, beside) = (to - from, point - from);
    i128::from(way.x) * i128::from(beside.y) - i128::from(way.y) * i128::from(beside.x)
}
