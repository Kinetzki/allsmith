//! Wires, as KiCad connects them.

use std::collections::BTreeSet;

use allsmith_electronics_model::Point;

use super::places::Places;
use crate::runs::{Effort, Runs};

pub(super) struct Lines {
    /// The pieces of each wire. One is cut where something meets it that KiCad cannot put exactly on it.
    pub pieces: Vec<Vec<[Point; 2]>>,
    /// Where a wire ends within another one of the same direction. KiCad needs a dot there.
    pub overlaps: BTreeSet<Point>,
}

impl Lines {
    /// `places` knows all ends of the wires, and everything else that can meet them. None when there are too many
    /// slanted wires to compare with all places.
    pub fn new(wires: &[(Point, Point)], places: &Places) -> Option<Self> {
        let all = places.all();
        let runs = Runs::new(wires.iter().copied());
        let mut effort = Effort::new();
        let mut on_runs: Vec<Vec<Point>> = vec![Vec::new(); runs.len()];
        let mut of_runs: Vec<Vec<(Point, Point)>> = vec![Vec::new(); runs.len()];
        for touch in runs.touches(&all, 0, &mut effort)? {
            on_runs[touch.run].push(all[touch.place]);
        }
        let mut pieces = Vec::with_capacity(wires.len());
        for ((from, to), run) in wires.iter().zip(&runs.of_lines) {
            let mut inside = Vec::new();
            if let Some(run) = *run {
                of_runs[run].push((*from.min(to), *from.max(to)));
                if places.moved() > 0 {
                    inside = within(&on_runs[run], *from, *to).map(|at| places.of(at)).collect();
                    effort.spend(inside.len())?;
                }
            }
            pieces.push(cut([places.of(*from), places.of(*to)], inside));
        }
        Some(Self { pieces, overlaps: of_runs.into_iter().flat_map(overlaps).collect() })
    }

    /// Each wire in one piece, whatever meets it.
    pub fn uncut(wires: &[(Point, Point)], places: &Places) -> Self {
        let whole = |(from, to): &(Point, Point)| cut([places.of(*from), places.of(*to)], Vec::new());
        Self { pieces: wires.iter().map(whole).collect(), overlaps: BTreeSet::new() }
    }
}

/// Those of the sorted places that lie between the ends of a wire, in the order in which it passes them.
fn within(sorted: &[Point], from: Point, to: Point) -> Box<dyn Iterator<Item = Point> + '_> {
    let first = sorted.partition_point(|at| *at <= from.min(to));
    let after = sorted.partition_point(|at| *at < from.max(to)).max(first);
    let inside = sorted[first..after].iter().copied();
    if from < to { Box::new(inside) } else { Box::new(inside.rev()) }
}

fn cut([from, to]: [Point; 2], inside: Vec<Point>) -> Vec<[Point; 2]> {
    let is_beside = |at: &Point| {
        let (along, away) = (to - from, *at - from);
        i128::from(along.x) * i128::from(away.y) != i128::from(along.y) * i128::from(away.x)
    };
    let mut corners = vec![from];
    if inside.iter().any(is_beside) {
        corners.extend(inside);
    }
    corners.push(to);
    corners.dedup();
    corners.windows(2).map(|ends| [ends[0], ends[1]]).collect()
}

/// The ends that lie inside of another wire. All of these lie on one line, each with its lesser end first.
fn overlaps(mut wires: Vec<(Point, Point)>) -> Vec<Point> {
    wires.sort_unstable();
    let mut ends: Vec<Point> = wires.iter().flat_map(|(from, to)| [*from, *to]).collect();
    ends.sort_unstable();
    ends.dedup();
    let mut begun = wires.iter().peekable();
    let mut reach = None;
    ends.retain(|end| {
        while let Some((_, to)) = begun.next_if(|(from, _)| from < end) {
            reach = reach.max(Some(*to));
        }
        reach > Some(*end)
    });
    ends
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(wires: &[(Point, Point)], others: &[Point]) -> Lines {
        let mut places = Places::default();
        for (from, to) in wires {
            places.add(*from);
            places.add(*to);
        }
        for at in others {
            places.add(*at);
        }
        Lines::new(wires, &places).unwrap()
    }

    #[test]
    fn t_kicad_05_wires_that_lie_over_each_other_get_dots() {
        let p = |x: i64| Point::um(x, 0);
        let wires = [(p(0), p(10)), (p(20), p(10)), (p(15), p(30)), (p(40), p(50)), (Point::um(5, 0), Point::um(5, 9))];
        let lines = lines(&wires, &[]);
        assert_eq!(lines.overlaps, BTreeSet::from([p(15), p(20)]));
        assert!(lines.pieces.iter().zip(wires).all(|(pieces, (from, to))| *pieces == [[from, to]]));
    }

    #[test]
    fn t_kicad_05_a_slanted_wire_still_meets_what_it_met() {
        let (from, to, middle) = (Point::nm(0, 0), Point::nm(300, 900), Point::nm(150, 450));
        let on_grid = Point::nm(200, 500);
        assert_eq!(lines(&[(from, to)], &[middle]).pieces, [[[from, on_grid], [on_grid, to]]]);
        assert_eq!(lines(&[(to, from)], &[middle]).pieces, [[[to, on_grid], [on_grid, from]]]);
        assert_eq!(lines(&[(from, to)], &[Point::nm(100, 300)]).pieces, [[[from, to]]]);
        assert_eq!(lines(&[(from, Point::nm(40, 0))], &[]).pieces, [[[from; 2]; 0]]);
    }
}
