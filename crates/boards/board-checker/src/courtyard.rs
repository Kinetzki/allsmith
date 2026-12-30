use std::{collections::BTreeSet, sync::Arc};

use allsmith_electronics_model::{Bounds, Layer, Point, Side};
use allsmith_electronics_state::{FootprintOwner, PlacedFootprint};

use crate::{
    lines::{Line, lines, meeting},
    off_limits::OffLimits,
    overlap::overlap,
};

/// KiCad makes every courtyard smaller by this much, so that components may touch.
pub const SHRINK: f64 = 5_000.0;
/// Ends that are this near belong together, as in KiCad.
const GAP: i64 = 20_000;
/// So many pairs of sides are looked at. Courtyards that make sense have far fewer beside each other.
const MOST_PAIRS: usize = 10_000_000;

type Path = Vec<Point>;

/// The room that a component needs on one side of the board.
pub struct Courtyard {
    pub owner: FootprintOwner,
    pub side: Side,
    /// What lies in an odd number of them belongs to it.
    rings: Vec<Path>,
    pub bounds: Bounds,
}

pub struct Malformed {
    pub owner: FootprintOwner,
    pub side: Side,
    pub at: Point,
    /// Goes on after the name of the courtyard.
    pub reason: &'static str,
}

/// Of all components that have a place and ask for room.
pub fn courtyards(footprints: &[Arc<PlacedFootprint>]) -> Vec<Result<Courtyard, Malformed>> {
    let placed = footprints.iter().filter(|footprint| footprint.is_placed);
    placed.flat_map(|footprint| [Side::Front, Side::Back].into_iter().filter_map(|side| of(footprint, side))).collect()
}

/// All pairs that take each other's room on the same side of the board, with a place where they do.
pub fn overlaps<'c>(courtyards: &'c [&'c Courtyard]) -> impl Iterator<Item = (&'c Courtyard, &'c Courtyard, Point)> {
    courtyards.iter().enumerate().flat_map(move |(index, own)| {
        courtyards[index + 1..].iter().filter_map(move |other| {
            let is_near = own.side == other.side && own.bounds.overlaps(&other.bounds);
            let at = is_near.then(|| own.shares(other, 2.0 * SHRINK)).flatten()?;
            Some((*own, *other, at))
        })
    })
}

impl Courtyard {
    /// A place where both are wider than this.
    pub fn shares(&self, other: &Self, least: f64) -> Option<Point> {
        self.shares_with(&other.rings, least)
    }

    pub fn shares_with(&self, rings: &[Path], least: f64) -> Option<Point> {
        overlap(&self.rings, rings).filter(|shared| shared.thickness > least).map(|shared| shared.at)
    }

    /// What others have to stay out of.
    pub fn room(&self) -> Option<OffLimits> {
        OffLimits::within(self.rings.clone())
    }
}

fn of(footprint: &PlacedFootprint, side: Side) -> Option<Result<Courtyard, Malformed>> {
    let (owner, frame) = (footprint.owner, footprint.frame());
    let (mut rings, mut open) = (Vec::new(), Vec::new());
    let drawings = footprint.footprint.drawings.iter();
    for drawing in drawings.filter(|drawing| footprint.layer(drawing.layer) == Layer::Courtyard(side)) {
        let path: Path = drawing.shape.path().into_iter().map(|point| frame.point(point)).collect();
        if drawing.shape.is_closed() { rings.push(path) } else { open.push(path) }
    }
    match joined(open) {
        Ok(closed) => rings.extend(closed),
        Err(at) => return Some(Err(Malformed { owner, side, at, reason: "is not closed" })),
    }
    if let Some((at, reason)) = crossing(&rings) {
        return Some(Err(Malformed { owner, side, at, reason }));
    }
    let bounds = Bounds::of(rings.iter().flatten().copied())?;
    Some(Ok(Courtyard { owner, side, rings, bounds }))
}

/// Puts lines together end to end until all are closed. Fails with a place where one ends and none goes on.
fn joined(paths: Vec<Path>) -> Result<Vec<Path>, Point> {
    let is_more_than_a_dot = |path: &Path| path.iter().any(|point| *point != path[0]);
    let mut paths: Vec<Option<Path>> = paths.into_iter().filter(is_more_than_a_dot).map(Some).collect();
    let all_ends =
        paths.iter().flatten().enumerate().flat_map(|(index, path)| ends(path).map(|end| (cell(end), end, index)));
    let mut free: BTreeSet<([i64; 2], Point, usize)> = all_ends.collect();
    let mut rings = Vec::new();
    for start in 0..paths.len() {
        let Some(mut ring) = paths[start].take() else { continue };
        for end in ends(&ring) {
            free.remove(&(cell(end), end, start));
        }
        while ring.len() < 3 || ring[0].distance(ring[ring.len() - 1]) > GAP as f64 {
            let [_, end] = ends(&ring);
            let [x, y] = cell(end);
            let first = |x, y| ([x, y], Point::nm(i64::MIN, i64::MIN), 0);
            let around = (x - 1..=x + 1).flat_map(|x| free.range(first(x, y - 1)..first(x, y + 2)));
            let near = around.map(|(_, other, index)| (other.distance(end), *index));
            let next = near.filter(|(gap, _)| *gap <= GAP as f64).min_by(|(a, _), (b, _)| a.total_cmp(b));
            let (_, index) = next.ok_or(end)?;
            let mut path = paths[index].take().ok_or(end)?;
            let [from, to] = ends(&path);
            for end in [from, to] {
                free.remove(&(cell(end), end, index));
            }
            if to.distance(end) < from.distance(end) {
                path.reverse();
            }
            // As in KiCad, its first point gives way to the end that it is near to.
            ring.extend(path.into_iter().skip(1));
        }
        ring.pop();
        rings.push(ring);
    }
    Ok(rings)
}

fn ends(path: &Path) -> [Point; 2] {
    [path[0], path[path.len() - 1]]
}

/// Ends that belong together lie in the same square of this grid or in neighbouring ones.
fn cell(end: Point) -> [i64; 2] {
    [end.x, end.y].map(|along| along.div_euclid(GAP))
}

/// Where rings cross themselves or each other, or run along the same line twice, and what is wrong there. They may
/// share corners.
fn crossing(rings: &[Path]) -> Option<(Point, &'static str)> {
    let sides = rings.iter().flat_map(|ring| lines(ring)).filter(|[a, b]| a != b);
    let mut sides: Vec<Line> = sides.map(|[a, b]| if a < b { [a, b] } else { [b, a] }).collect();
    sides.sort_unstable();
    let mut pairs = 0;
    for (index, side) in sides.iter().enumerate() {
        for other in sides[index + 1..].iter().take_while(|other| other[0].x <= side[1].x) {
            pairs += 1;
            if pairs > MOST_PAIRS {
                return Some((side[0], "is too complicated to check"));
            }
            if are_level(side, other)
                && (other == side || !shares_corner(side, other))
                && let Some(at) = meeting(*side, *other)
            {
                return Some((at, "crosses itself"));
            }
        }
    }
    None
}

/// Whether their heights overlap. Much cheaper than looking for the place where they meet.
fn are_level([a, b]: &Line, [c, d]: &Line) -> bool {
    a.y.min(b.y) <= c.y.max(d.y) && c.y.min(d.y) <= a.y.max(b.y)
}

fn shares_corner(a: &Line, b: &Line) -> bool {
    a.iter().any(|corner| b.contains(corner))
}
