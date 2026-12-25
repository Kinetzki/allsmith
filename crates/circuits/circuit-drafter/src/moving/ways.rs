//! Ways at right angles for wires whose end has moved. Each follows a chain of them, from the point where it is held to
//! one of its joints, and then leads to the new end.

use allsmith_electronics_model::Point;

use crate::sheet::GRID;

/// How many lines of the grid are tried between the two ends of a way, and to either side of them.
const BETWEEN: i64 = 64;
const BESIDE: i64 = 24;

/// With one new corner, the most natural ones first.
pub fn bent(chain: &[Point], end: Point) -> impl Iterator<Item = Vec<Point>> {
    let last = last_joint(chain);
    // The corner in front of the last wire goes along. Otherwise the last wire gets a corner, or an earlier one.
    let joints = last.checked_sub(1).into_iter().chain([last]).chain((0..last.saturating_sub(1)).rev());
    [true, false].into_iter().flat_map(move |goes_on| {
        joints.clone().map(move |joint| {
            let start = chain[joint];
            let is_level_first = is_level(chain, joint) == goes_on;
            let corner = if is_level_first { Point::nm(end.x, start.y) } else { Point::nm(start.x, end.y) };
            follow(chain, joint, &[corner, end])
        })
    })
}

/// With a step in the middle.
pub fn stepped(chain: &[Point], end: Point) -> impl Iterator<Item = Vec<Point>> {
    (0..=last_joint(chain)).flat_map(move |joint| {
        let (start, is_level) = (chain[joint], is_level(chain, joint));
        [is_level, !is_level].into_iter().flat_map(move |is_level_first| {
            let (from, to) = if is_level_first { (start.x, end.x) } else { (start.y, end.y) };
            stops(from, to).map(move |stop| {
                let step = if is_level_first {
                    [Point::nm(stop, start.y), Point::nm(stop, end.y)]
                } else {
                    [Point::nm(start.x, stop), Point::nm(end.x, stop)]
                };
                follow(chain, joint, &[step[0], step[1], end])
            })
        })
    })
}

/// Without corners that are none, and without steps back.
pub fn tidy(points: Vec<Point>) -> Vec<Point> {
    let mut way: Vec<Point> = Vec::with_capacity(points.len());
    for point in points {
        while let [.., before, last] = way[..]
            && (before.x == last.x && last.x == point.x || before.y == last.y && last.y == point.y)
        {
            way.pop();
        }
        if way.last() != Some(&point) {
            way.push(point);
        }
    }
    way
}

/// Apart from the end that has moved. A chain without wires has only that.
fn last_joint(chain: &[Point]) -> usize {
    chain.len().saturating_sub(2)
}

/// Whether the wire behind a joint runs from left to right.
fn is_level(chain: &[Point], joint: usize) -> bool {
    chain.get(joint + 1).is_none_or(|next| next.y == chain[joint].y)
}

fn follow(chain: &[Point], joint: usize, rest: &[Point]) -> Vec<Point> {
    [&chain[..=joint], rest].concat()
}

/// Where a way can turn on its way along an axis: from its end back to its start, then beyond both.
fn stops(start: i64, end: i64) -> impl Iterator<Item = i64> {
    let back = if start < end { -GRID } else { GRID };
    let steps = (start - end).abs() / GRID;
    let between = (1..=steps.min(BETWEEN)).map(move |step| end + step * back).filter(move |stop| *stop != start);
    let beside = (1..=BESIDE).flat_map(move |step| [end - step * back, start + step * back]);
    between.chain(beside)
}
