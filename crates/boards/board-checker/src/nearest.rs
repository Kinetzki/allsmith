use allsmith_electronics_model::{Patch, Point};

use crate::lines::{Line, along, lines, meeting, surrounds};

/// Where two surfaces come closest, as a place on each. Where they overlap, both lie in the overlap.
#[derive(Debug, Clone, Copy)]
pub struct Nearest {
    pub own: Point,
    pub other: Point,
}

impl Nearest {
    /// None when one of them is empty.
    pub fn between(own: &Patch, other: &Patch) -> Option<Self> {
        let within = |ring: &[Point], core: &[Point]| core.first().copied().filter(|corner| surrounds(ring, *corner));
        let way = shortest_way(lines(&own.core), lines(&other.core))?;
        let inside = || within(&other.core, &own.core).or_else(|| within(&own.core, &other.core));
        let [from, to] = if way[0] == way[1] { way } else { inside().map_or(way, |corner| [corner, corner]) };
        Some(Self { own: towards(from, to, own.radius), other: towards(to, from, other.radius) })
    }

    /// The same for lines without a width. What they surround does not count.
    pub fn to_lines(own: &Patch, others: impl Iterator<Item = Line> + Clone) -> Option<Self> {
        let [from, to] = shortest_way(lines(&own.core), others)?;
        Some(Self { own: towards(from, to, own.radius), other: to })
    }

    pub fn gap(self) -> f64 {
        self.own.distance(self.other)
    }

    pub fn middle(self) -> Point {
        along([self.own, self.other], 0.5)
    }
}

/// Without length when a line of one crosses or touches one of the others.
fn shortest_way(a: impl Iterator<Item = Line> + Clone, b: impl Iterator<Item = Line> + Clone) -> Option<Line> {
    let mut shortest: Option<(f64, Line)> = None;
    for one in a {
        for other in b.clone() {
            if shortest.is_some_and(|(length, _)| between_boxes(one, other) > length) {
                continue;
            }
            if let Some(at) = meeting(one, other) {
                return Some([at, at]);
            }
            let ways = [
                [one[0], on_line(one[0], other)],
                [one[1], on_line(one[1], other)],
                [on_line(other[0], one), other[0]],
                [on_line(other[1], one), other[1]],
            ];
            for way in ways {
                let length = way[0].distance(way[1]);
                if shortest.is_none_or(|(least, _)| length < least) {
                    shortest = Some((length, way));
                }
            }
        }
    }
    shortest.map(|(_, way)| way)
}

/// Never more than the distance of the lines, and much cheaper.
fn between_boxes([a, b]: Line, [c, d]: Line) -> f64 {
    let apart = |a: i64, b: i64, c: i64, d: i64| (c.min(d) - a.max(b)).max(a.min(b) - c.max(d));
    apart(a.x, b.x, c.x, d.x).max(apart(a.y, b.y, c.y, d.y)) as f64
}

fn on_line(point: Point, line: Line) -> Point {
    let [way, beside] = [line[1] - line[0], point - line[0]].map(|way| [way.x as f64, way.y as f64]);
    let square = way[0] * way[0] + way[1] * way[1];
    if square == 0.0 {
        return line[0];
    }
    along(line, ((beside[0] * way[0] + beside[1] * way[1]) / square).clamp(0.0, 1.0))
}

/// `by` nanometres further, but no further than to the end.
fn towards(from: Point, to: Point, by: i64) -> Point {
    let way = from.distance(to);
    if way > by as f64 { along([from, to], by as f64 / way) } else { to }
}
