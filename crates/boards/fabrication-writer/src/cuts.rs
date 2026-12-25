//! Joins the holes of a polygon with its border, because a contour in a Gerber file has only one.

use std::{
    cmp::Reverse,
    iter::{from_fn, successors},
    ops::Range,
};

use allsmith_electronics_model::{Point, Region};

/// Leads from the first corner of a hole to the left, because only level and upright cuts are allowed.
struct Cut {
    /// Where the side that it meets begins, among all corners.
    side: usize,
    end: Point,
    /// The corners of the hole, without the last one, which repeats the first.
    hole: Range<usize>,
}

/// One border that leads along a cut to each hole and back.
pub fn without_holes(region: &Region) -> Vec<Point> {
    if region.outline.is_empty() || region.holes.is_empty() {
        return region.outline.clone();
    }
    let mut holes: Vec<_> =
        region.holes.iter().filter(|hole| !hole.is_empty()).map(|hole| from_the_left(hole)).collect();
    // Every cut then meets the border or a hole that comes before its own.
    holes.sort_unstable();

    let mut corners: Vec<Point> = Vec::new();
    // Of each corner the one to go on with. The last of a hole has none until a cut leads there.
    let mut next: Vec<Option<usize>> = Vec::new();
    let mut rings: Vec<Range<usize>> = Vec::new();
    for ring in [&region.outline].into_iter().chain(&holes) {
        let first = corners.len();
        corners.extend(ring.iter().chain(ring.first()));
        let last = corners.len() - 1;
        next.extend((first + 1..=last).map(Some).chain([None]));
        rings.push(first..last);
    }
    for Cut { side, end, hole } in cuts(&corners, &rings) {
        let there = corners.len();
        corners.extend([end, end]);
        next.extend([Some(hole.start), next[side]]);
        next[hole.end] = Some(there + 1);
        next[side] = Some(there);
    }
    let mut border: Vec<_> = successors(Some(0), |at| next[*at]).map(|at| corners[at]).collect();
    border.dedup();
    border.pop();
    border
}

/// The same ring, but its leftmost corner comes first.
fn from_the_left(ring: &[Point]) -> Vec<Point> {
    let leftmost = (0..ring.len()).min_by_key(|index| ring[*index]).unwrap_or(0);
    [&ring[leftmost..], &ring[..leftmost]].concat()
}

/// One for each hole. Of those that meet the same side, the one farthest from its beginning comes first.
fn cuts(corners: &[Point], rings: &[Range<usize>]) -> Vec<Cut> {
    let ends = |side: usize| (corners[side], corners[side + 1]);
    let lowest = |side: &usize| corners[*side].y.min(corners[side + 1].y);
    let highest = |side: &usize| corners[*side].y.max(corners[side + 1].y);
    let mut sides: Vec<_> = rings.iter().cloned().flatten().collect();
    sides.sort_unstable_by_key(lowest);
    let mut holes = rings[1..].to_vec();
    holes.sort_by_key(|hole| corners[hole.start].y);

    let mut above = sides.into_iter().peekable();
    let mut beside = Vec::new();
    let mut cuts = Vec::new();
    for hole in holes {
        let start = corners[hole.start];
        beside.extend(from_fn(|| above.next_if(|side| lowest(side) <= start.y)));
        beside.retain(|side| highest(side) >= start.y);
        let earlier = beside.iter().filter(|side| **side < hole.start);
        let meetings = earlier.filter_map(|side| Some((meeting_to_the_left(start, ends(*side))?, *side)));
        if let Some((x, side)) = meetings.max() {
            cuts.push(Cut { side, end: Point::nm(x, start.y), hole });
        }
    }
    let along = |cut: &Cut| (cut.end.x - corners[cut.side].x).abs() + (cut.end.y - corners[cut.side].y).abs();
    cuts.sort_unstable_by_key(|cut| (cut.side, Reverse(along(cut))));
    cuts
}

/// Where a level line from the start to the left meets a side at the same height, as near to the start as possible.
fn meeting_to_the_left(start: Point, (from, to): (Point, Point)) -> Option<i64> {
    let x = if from.y == to.y {
        from.x.max(to.x).min(start.x)
    } else {
        let part = (start.y - from.y) as f64 / (to.y - from.y) as f64;
        from.x + ((to.x - from.x) as f64 * part).round() as i64
    };
    (from.x.min(to.x)..=start.x).contains(&x).then_some(x)
}
