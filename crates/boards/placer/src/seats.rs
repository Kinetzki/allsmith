use allsmith_electronics_model::{Bounds, Point};

use crate::{
    GRID,
    connectors::{Front, Way},
    parts::Part,
};

/// Where the origin of a component may lie so that it stands at a straight piece of the board's edge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seat {
    /// Quarter turns.
    pub turn: usize,
    /// The way out of the board.
    pub out: Way,
    /// From here to there along the edge.
    pub from: i64,
    pub to: i64,
    /// The other coordinate.
    pub level: i64,
    /// From the origin to the edge.
    pub edge: i64,
}

impl Seat {
    pub fn point(&self, along: i64) -> Point {
        if self.out.is_level() { Point::nm(self.level, along) } else { Point::nm(along, self.level) }
    }

    pub fn along(&self, point: Point) -> i64 {
        if self.out.is_level() { point.y } else { point.x }
    }

    pub fn across(&self, point: Point) -> i64 {
        if self.out.is_level() { point.x } else { point.y }
    }

    /// What does not reach over the edge of a room that is seen from the origin.
    pub fn inside(&self, Bounds { mut min, mut max }: Bounds) -> Option<Bounds> {
        match self.out {
            Way(0) => max.x = max.x.min(self.edge),
            Way(1) => max.y = max.y.min(self.edge),
            Way(2) => min.x = min.x.max(-self.edge),
            _ => min.y = min.y.max(-self.edge),
        }
        (min.x < max.x && min.y < max.y).then_some(Bounds { min, max })
    }
}

/// A straight piece of the edge along x or y, and where it leads out of the board.
#[derive(Debug, PartialEq, Eq)]
pub struct Rim {
    from: Point,
    to: Point,
    out: Way,
}

/// No component stands at a shorter piece.
const SHORTEST: i64 = 3_000_000;

pub fn rims(edge: &[Point]) -> Vec<Rim> {
    let corners = without_straight_corners(edge);
    let next = corners.iter().cycle().skip(1);
    let sides = || corners.iter().zip(next.clone());
    // Twice the area, positive when the edge runs counterclockwise.
    let area: i128 = sides().map(|(a, b)| i128::from(a.x) * i128::from(b.y) - i128::from(b.x) * i128::from(a.y)).sum();
    let rims = sides().filter_map(|(from, to)| {
        let [x, y] = [to.x - from.x, to.y - from.y];
        if (x != 0 && y != 0) || x.abs().max(y.abs()) < SHORTEST {
            return None;
        }
        let ahead = if x != 0 { Way(if x > 0 { 0 } else { 2 }) } else { Way(if y > 0 { 1 } else { 3 }) };
        let out = if area > 0 { ahead.turned(3) } else { ahead.turned(1) };
        Some(Rim { from: Point::min(*from, *to), to: Point::max(*from, *to), out })
    });
    rims.collect()
}

fn without_straight_corners(edge: &[Point]) -> Vec<Point> {
    let mut kept: Vec<Point> = Vec::new();
    let is_straight = |a: Point, b: Point, c: Point| (a.x == b.x && b.x == c.x) || (a.y == b.y && b.y == c.y);
    for corner in edge {
        if let [.., before, last] = kept[..]
            && is_straight(before, last, *corner)
        {
            kept.pop();
        }
        kept.push(*corner);
    }
    while let [first, second, .., last] = kept[..]
        && is_straight(last, first, second)
    {
        kept.remove(0);
    }
    while let [first, .., before, last] = kept[..]
        && is_straight(before, last, first)
    {
        kept.pop();
    }
    kept
}

/// All places along the edge at which a component faces outwards.
pub fn seats(part: &Part, rims: &[Rim], edge_gap: i64) -> Vec<Seat> {
    let Some(front) = part.front else { return Vec::new() };
    let mut seats = Vec::new();
    for rim in rims {
        for (turn, pose) in part.poses.iter().enumerate() {
            let own = |way: Way| way.on(part.placed.side).turned(turn);
            let (width, height) = (pose.bounds.width(), pose.bounds.height());
            let is_long_side = if rim.out.is_level() { height >= width } else { width >= height };
            let edge = match front {
                Front::Known(way, edge) if own(way) == rim.out => edge,
                Front::Unknown if is_long_side => rim.out.reach(pose.bounds),
                _ => continue,
            };
            let edge = pose.pads.map_or(edge, |pads| edge.max(rim.out.reach(pads) + edge_gap));
            let room = pose.bounds.grown(part.air);
            let along = |point: Point| if rim.out.is_level() { point.y } else { point.x };
            let from = up(along(rim.from) - along(room.min));
            let to = down(along(rim.to) - along(room.max));
            if from > to {
                continue;
            }
            let level = match rim.out {
                Way(0) => down(rim.from.x - edge),
                Way(1) => down(rim.from.y - edge),
                Way(2) => up(rim.from.x + edge),
                _ => up(rim.from.y + edge),
            };
            seats.push(Seat { turn, out: rim.out, from, to, level, edge });
        }
    }
    seats
}

/// To the grid.
fn down(value: i64) -> i64 {
    value.div_euclid(GRID) * GRID
}

fn up(value: i64) -> i64 {
    down(value + GRID - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn um(corners: &[[i64; 2]]) -> Vec<Point> {
        corners.iter().map(|[x, y]| Point::um(*x, *y)).collect()
    }

    #[test]
    fn t_place_01_every_long_side_of_the_edge_knows_where_the_outside_is() {
        // An L with a corner in the middle of its lower side, and with a slanted and a short side.
        let corners = [
            [0, 0],
            [20_000, 0],
            [40_000, 0],
            [40_000, 10_000],
            [30_000, 20_000],
            [12_000, 20_000],
            [12_000, 22_000],
            [0, 22_000],
        ];
        let rim = |from: [i64; 2], to: [i64; 2], out| Rim { from: um(&[from])[0], to: um(&[to])[0], out: Way(out) };
        let mut expected = vec![
            rim([0, 0], [40_000, 0], 3),
            rim([40_000, 0], [40_000, 10_000], 0),
            rim([12_000, 20_000], [30_000, 20_000], 1),
            rim([0, 22_000], [12_000, 22_000], 1),
            rim([0, 0], [0, 22_000], 2),
        ];
        assert_eq!(rims(&um(&corners)), expected);

        let mut clockwise = um(&corners);
        clockwise.reverse();
        let mut found = rims(&clockwise);
        for rims in [&mut found, &mut expected] {
            rims.sort_by_key(|rim| (rim.from, rim.to));
        }
        assert_eq!(found, expected);
        assert_eq!(rims(&[]), []);
    }
}
