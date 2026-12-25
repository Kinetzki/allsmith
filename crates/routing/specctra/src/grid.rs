//! Places and lengths as the router counts them.

use std::fmt;

use allsmith_electronics_model::{Bounds, Point};
use i_triangle::i_overlay::i_float::int::point::IntPoint;

/// The unit of the files, in nanometres.
pub const STEP: i64 = 100;

/// The router's numbers end here, and it leaves four fifths of them free.
const LARGEST: i64 = 1 << 25;

/// A place, in steps from somewhere that both sides know.
pub type Spot = IntPoint<i64>;

pub fn spot(point: Point, from: Point) -> Spot {
    let Point { x, y } = point - from;
    Spot::new(steps(x), steps(y))
}

pub fn steps(nm: i64) -> i64 {
    (nm + STEP / 2).div_euclid(STEP)
}

/// For what must not become smaller, such as a distance.
pub fn steps_up(nm: i64) -> i64 {
    (nm + STEP - 1).div_euclid(STEP)
}

/// The place that both sides count from: the middle of the board, so that the numbers stay small. Everything that lies
/// on a grid of whole steps keeps its exact place.
pub fn origin(board: Bounds) -> Point {
    let middle = board.center();
    Point::nm(steps(middle.x) * STEP, steps(middle.y) * STEP)
}

/// To how many nanometres the router rounds the places on a board of this size. From 1.3 m on it takes a larger unit
/// than that of the files.
pub fn precision(board: Bounds) -> i64 {
    let farthest = [board.min, board.max].map(|corner| spot(corner, origin(board)));
    let largest = farthest.iter().map(|corner| corner.x.abs().max(corner.y.abs())).fold(0, i64::max);
    if 5 * largest < LARGEST { STEP } else { 10 * STEP }
}

/// Steps as micrometres, which is how the files give them.
pub struct Um(pub i64);

impl fmt::Display for Um {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.0 < 0 { "-" } else { "" };
        let (whole, tenth) = (self.0.unsigned_abs() / 10, self.0.unsigned_abs() % 10);
        if tenth == 0 { write!(f, "{sign}{whole}") } else { write!(f, "{sign}{whole}.{tenth}") }
    }
}

pub struct At(pub Spot);

impl fmt::Display for At {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", Um(self.0.x), Um(self.0.y))
    }
}
