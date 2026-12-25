use std::collections::{BTreeMap, HashMap};

use allsmith_electronics_model::Point;

use crate::{
    drawing::{End, Place},
    places::{Places, cross},
};

const LEVEL: Point = Point::nm(1, 0);
const UPRIGHT: Point = Point::nm(0, 1);

/// Finds the wires that pass over a place.
pub struct Lines<'a> {
    /// Nearly all wires are level or upright, so those are looked up by the line that they lie on.
    lines: BTreeMap<Line, Vec<Reach<'a>>>,
    /// The slanted ones over each place.
    slanted: HashMap<Place, Vec<End<'a>>>,
}

/// Its page, its direction in the smallest whole numbers, and its distance from the origin in a unit that depends on
/// the direction.
type Line = (usize, Point, i128);

/// From left to right, or upwards, which is also the order of `Point`.
struct Reach<'a> {
    from: Point,
    to: Point,
    wire: End<'a>,
}

impl<'a> Lines<'a> {
    /// No places will be asked for besides those of `ends`, which are sorted.
    pub fn new(wires: Vec<(Place, Point, End<'a>)>, ends: &[(Place, End<'a>)]) -> Self {
        let mut lines: BTreeMap<Line, Vec<Reach>> = BTreeMap::new();
        for ((page, a), b, wire) in wires {
            let (from, to) = (a.min(b), a.max(b));
            if let Some(direction) = direction(from, to) {
                let line = lines.entry((page, direction, cross(direction, from))).or_default();
                line.push(Reach { from, to, wire });
            }
        }
        lines.values_mut().for_each(|line| keep_farthest(line));

        let mut slanted: HashMap<Place, Vec<End>> = HashMap::new();
        let mut places = HashMap::new();
        for ((page, direction, _), line) in &lines {
            let (Some(first), Some(last)) = (line.first(), line.last()) else { continue };
            if [LEVEL, UPRIGHT].contains(direction) {
                continue;
            }
            let places = places.entry(*page).or_insert_with(|| Places::new(places_on(*page, ends)));
            places.between(first.from, last.to, &mut |at| {
                if let Some(wire) = passing(line, at) {
                    slanted.entry((*page, at)).or_default().push(wire);
                }
            });
        }
        Self { lines, slanted }
    }

    /// Not those that end there. Of several on one line, only one.
    pub fn over(&self, place: Place) -> impl Iterator<Item = End<'a>> {
        let (page, at) = place;
        let straight = [LEVEL, UPRIGHT].into_iter().filter_map(move |direction| {
            let line = self.lines.get(&(page, direction, cross(direction, at)))?;
            passing(line, at)
        });
        straight.chain(self.slanted.get(&place).into_iter().flatten().copied())
    }
}

fn places_on(page: usize, ends: &[(Place, End)]) -> Vec<Point> {
    let mut places: Vec<_> = ends.iter().filter(|((other, _), _)| *other == page).map(|((_, at), _)| *at).collect();
    places.dedup();
    places
}

/// None for a wire without a length.
fn direction(from: Point, to: Point) -> Option<Point> {
    let along = to - from;
    let (mut divisor, mut rest) = (along.x.abs(), along.y.abs());
    while rest != 0 {
        (divisor, rest) = (rest, divisor % rest);
    }
    (divisor != 0).then(|| Point::nm(along.x / divisor, along.y / divisor))
}

/// Afterwards each reaches as far as any before it, and names the wire that does. So the last one that begins before a
/// place tells whether any of them passes over it.
fn keep_farthest(line: &mut [Reach]) {
    line.sort_by_key(|reach| reach.from);
    for index in 1..line.len() {
        if line[index].to < line[index - 1].to {
            (line[index].to, line[index].wire) = (line[index - 1].to, line[index - 1].wire);
        }
    }
}

fn passing<'a>(line: &[Reach<'a>], at: Point) -> Option<End<'a>> {
    let before = line.partition_point(|reach| reach.from < at);
    line[..before].last().filter(|reach| at < reach.to).map(|reach| reach.wire)
}
