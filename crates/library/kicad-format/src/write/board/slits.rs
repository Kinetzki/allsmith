//! Filled copper as KiCad stores it: one closed line, which goes to every hole and back through a slit without a width.

use allsmith_electronics_model::{Point, Region};

/// The number of the ring that holds all others.
const OUTLINE: usize = 0;

/// As `SHAPE_POLY_SET::Fracture` does it: from the leftmost corner of each hole straight to the left, up to the next
/// edge. That edge belongs to the outline or to a hole that comes before this one, so all of them end up joined.
pub fn in_one_line(region: &Region) -> Vec<Point> {
    let rings: Vec<&[Point]> = region.rings().filter(|ring| !ring.is_empty()).collect();
    let leftmost = |ring: &&[Point]| (0..ring.len()).min_by_key(|index| (ring[*index].x, ring[*index].y)).unwrap_or(0);
    let mut starts: Vec<usize> = rings.iter().map(leftmost).collect();
    let Some(start) = starts.first_mut() else { return Vec::new() };
    *start = 0;
    let edges = Edges::new(&rings);
    let mut slits: Vec<Vec<Slit>> = vec![Vec::new(); rings.len()];
    for hole in 1..rings.len() {
        // A hole that has nothing on its left lies outside, where it takes nothing away.
        let Some((ring, edge, at)) = edges.left_of(hole, &starts) else { continue };
        slits[ring].push(Slit { edge, at, hole });
    }
    for (ring, slits) in rings.iter().zip(&mut slits) {
        // In the order in which they come along each edge.
        slits.sort_by_key(|slit| (slit.edge, square_distance(ring[slit.edge], slit.at)));
    }
    walk(&rings, &starts, &slits)
}

/// Where a line leaves an edge to go to a hole.
#[derive(Clone)]
struct Slit {
    /// Begins at the corner with this number.
    edge: usize,
    at: Point,
    hole: usize,
}

/// A ring that the line goes around, and how far it has come.
struct Visit {
    ring: usize,
    /// How many corners are done, counted from where the line entered.
    done: usize,
    /// The next of the ring's slits, among those of the edge behind the last corner.
    slit: usize,
    /// Where the line goes on once it is around.
    way_back: Option<Point>,
}

/// Holes can hang on each other in a long chain, so this keeps its own account instead of calling itself.
fn walk(rings: &[&[Point]], starts: &[usize], slits: &[Vec<Slit>]) -> Vec<Point> {
    let mut line = Vec::new();
    let enter = |ring: usize, way_back: Option<Point>| Visit { ring, done: 0, slit: 0, way_back };
    let mut visits = vec![enter(OUTLINE, None)];
    while let Some(visit) = visits.last_mut() {
        let (ring, start) = (rings[visit.ring], starts[visit.ring]);
        let corner = |done: usize| (start + done) % ring.len();
        if visit.done > 0 {
            let edge = corner(visit.done - 1);
            let slits = &slits[visit.ring];
            let first = slits.partition_point(|slit| slit.edge < edge);
            if let Some(slit) = slits.get(first + visit.slit).filter(|slit| slit.edge == edge) {
                visit.slit += 1;
                line.push(slit.at);
                let next = enter(slit.hole, Some(slit.at));
                visits.push(next);
                continue;
            }
        }
        if visit.done < ring.len() {
            line.push(ring[corner(visit.done)]);
            visit.done += 1;
            visit.slit = 0;
            continue;
        }
        if let Some(way_back) = visit.way_back {
            line.extend([ring[start], way_back]);
        }
        visits.pop();
    }
    line.dedup();
    line
}

/// All edges, sorted into rows by their height, so that only a few have to be looked at for each hole.
struct Edges<'r> {
    rings: &'r [&'r [Point]],
    lowest: i64,
    row_height: i64,
    /// The numbers of ring and corner.
    rows: Vec<Vec<(usize, usize)>>,
}

const EDGES_PER_ROW: usize = 8;
const MAX_ROWS: usize = 10_000;

impl<'r> Edges<'r> {
    fn new(rings: &'r [&'r [Point]]) -> Self {
        let heights = || rings.iter().flat_map(|ring| ring.iter()).map(|point| point.y);
        let (lowest, highest) = (heights().min().unwrap_or(0), heights().max().unwrap_or(0));
        let count = heights().count();
        let row_count = if rings.len() > 1 { (count / EDGES_PER_ROW).clamp(1, MAX_ROWS) } else { 1 };
        let row_height = (highest - lowest) / row_count as i64 + 1;
        let mut edges = Self { rings, lowest, row_height, rows: vec![Vec::new(); row_count] };
        if rings.len() > 1 {
            for (ring, corners) in rings.iter().enumerate() {
                for corner in 0..corners.len() {
                    let (from, to) = edges.ends(ring, corner);
                    let rows = edges.row(from.y.min(to.y))..=edges.row(from.y.max(to.y));
                    edges.rows[rows].iter_mut().for_each(|row| row.push((ring, corner)));
                }
            }
        }
        edges
    }

    fn row(&self, y: i64) -> usize {
        ((y - self.lowest) / self.row_height) as usize
    }

    fn ends(&self, ring: usize, corner: usize) -> (Point, Point) {
        let corners = self.rings[ring];
        (corners[corner], corners[(corner + 1) % corners.len()])
    }

    /// The nearest edge on the left of the start of a hole, and the place on it at the same height. Two holes can touch
    /// where both start. Then only one of them counts for the other, or they would hang on nothing but each other.
    fn left_of(&self, hole: usize, starts: &[usize]) -> Option<(usize, usize, Point)> {
        let start = |ring: usize| self.rings[ring][starts[ring]];
        let order = |ring: usize| (start(ring).x, start(ring).y, ring);
        let corner = start(hole);
        let comes_before = |ring: usize| ring == OUTLINE || order(ring) < order(hole);
        let edges = self.rows[self.row(corner.y)].iter().filter(|(ring, _)| comes_before(*ring));
        let hits = edges.filter_map(|(ring, edge)| {
            let (from, to) = self.ends(*ring, *edge);
            let x = crossing(from, to, corner.y)?;
            (x <= corner.x).then_some((*ring, *edge, Point::nm(x, corner.y)))
        });
        hits.max_by_key(|(_, _, at)| at.x)
    }
}

/// Where an edge is at this height. The right end for one that runs along it.
fn crossing(from: Point, to: Point, y: i64) -> Option<i64> {
    if !(from.y.min(to.y)..=from.y.max(to.y)).contains(&y) {
        return None;
    }
    if from.y == to.y {
        return Some(from.x.max(to.x));
    }
    let part = i128::from(to.x - from.x) * i128::from(y - from.y) / i128::from(to.y - from.y);
    Some(from.x + part as i64)
}

fn square_distance(a: Point, b: Point) -> i128 {
    let (x, y) = (i128::from(a.x - b.x), i128::from(a.y - b.y));
    x * x + y * y
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(x: i64, y: i64, side: i64) -> Vec<Point> {
        [(0, 0), (side, 0), (side, side), (0, side)].map(|(dx, dy)| Point::nm(x + dx, y + dy)).to_vec()
    }

    /// Twice the surface that a line goes around.
    fn doubled_area(line: &[Point]) -> i64 {
        let ends = line.iter().cycle().skip(1);
        line.iter().zip(ends).map(|(a, b)| a.x * b.y - a.y * b.x).sum()
    }

    fn turned(mut ring: Vec<Point>) -> Vec<Point> {
        ring.reverse();
        ring
    }

    #[test]
    fn a_surface_without_holes_stays_as_it_is() {
        let outline = square(0, 0, 10);
        assert_eq!(in_one_line(&Region { outline: outline.clone(), holes: Vec::new() }), outline);
    }

    #[test]
    fn t_kicad_05_a_line_goes_to_every_hole_and_back() {
        let hole = turned(square(4, 4, 2));
        let line = in_one_line(&Region { outline: square(0, 0, 10), holes: vec![hole] });
        let expected = [(0, 0), (10, 0), (10, 10), (0, 10), (0, 4), (4, 4), (4, 6), (6, 6), (6, 4), (4, 4), (0, 4)];
        assert_eq!(line, expected.map(|(x, y)| Point::nm(x, y)));
    }

    #[test]
    fn t_kicad_05_two_holes_that_start_in_one_point_both_stay() {
        let triangle = |corners: [(i64, i64); 3]| turned(corners.map(|(x, y)| Point::nm(x, y)).to_vec());
        let upper = triangle([(40, 50), (80, 60), (60, 90)]);
        let lower = triangle([(40, 50), (60, 10), (80, 40)]);
        for holes in [vec![upper.clone(), lower.clone()], vec![lower, upper]] {
            let region = Region { outline: square(0, 0, 100), holes };
            let line = in_one_line(&region);
            assert_eq!(doubled_area(&line), 2 * 100 * 100 - 1_400 - 1_400);
            assert!(region.rings().flatten().all(|corner| line.contains(corner)));
        }
    }

    #[test]
    fn t_kicad_05_no_surface_gets_lost_between_many_holes() {
        let holes = (0..40).flat_map(|x| (0..40).map(move |y| turned(square(20 * x + 5, 20 * y + 5 + x % 3, 9))));
        let region = Region { outline: square(0, 0, 1_000), holes: holes.collect() };
        let line = in_one_line(&region);
        assert_eq!(doubled_area(&line), 2 * (1_000 * 1_000 - 1_600 * 81));
        assert!(region.rings().flatten().all(|corner| line.contains(corner)));
    }
}
