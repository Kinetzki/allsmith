//! Whether the inside of an outline can be worked out in reasonable time.

use allsmith_doc_checks::{Check, ensure};

use crate::{Point, limits::MAX_CROSSINGS};

/// So many pairs of sides are looked at. Outlines that make sense have far fewer beside each other.
const MAX_PAIRS: usize = 50_000_000;

pub(super) fn not_tangled(field: &str, corners: &[Point]) -> Check {
    ensure(!is_tangled(corners), field, "is too tangled to work out its inside")
}

fn is_tangled(corners: &[Point]) -> bool {
    let reach = |sides: &[Side]| -> i128 { sides.iter().map(|side| i128::from(side.end - side.start)).sum() };
    let (by_x, by_y) = (sides(corners, |point| [point.x, point.y]), sides(corners, |point| [point.y, point.x]));
    // Where they are shorter, fewer of them lie beside each other.
    let mut sides = if reach(&by_x) <= reach(&by_y) { by_x } else { by_y };
    sides.sort_unstable_by_key(|side| side.start);
    let (mut pairs, mut crossings) = (0, 0);
    for (index, side) in sides.iter().enumerate() {
        for other in sides[index + 1..].iter().take_while(|other| other.start <= side.end) {
            pairs += 1;
            crossings += usize::from(side.crosses(other));
            if pairs > MAX_PAIRS || crossings > MAX_CROSSINGS {
                return true;
            }
        }
    }
    false
}

/// A side of the outline, seen along one axis.
struct Side {
    from: Point,
    to: Point,
    start: i64,
    end: i64,
    low: i64,
    high: i64,
}

/// `seen` gives the place along the axis and the one across it.
fn sides(corners: &[Point], seen: fn(Point) -> [i64; 2]) -> Vec<Side> {
    let next = corners.iter().cycle().skip(1);
    let side = |(from, to): (&Point, &Point)| {
        let ([along, across], [other_along, other_across]) = (seen(*from), seen(*to));
        let (start, end) = (along.min(other_along), along.max(other_along));
        Side { from: *from, to: *to, start, end, low: across.min(other_across), high: across.max(other_across) }
    };
    corners.iter().zip(next).map(side).collect()
}

impl Side {
    /// Sides that only touch, as neighbours do, do not count.
    fn crosses(&self, other: &Self) -> bool {
        self.low <= other.high && other.low <= self.high && self.parts(other) && other.parts(self)
    }

    /// Whether the ends of the other side lie left and right of this one.
    fn parts(&self, other: &Self) -> bool {
        let along = self.to - self.from;
        let turn = |point: Point| {
            let away = point - self.from;
            (i128::from(along.x) * i128::from(away.y) - i128::from(along.y) * i128::from(away.x)).signum()
        };
        turn(other.from) * turn(other.to) < 0
    }
}
