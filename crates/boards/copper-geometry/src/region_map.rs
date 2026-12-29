use allsmith_electronics_model::{Bounds, Point, Region};

use crate::distance::{ROUNDING, between};

const MOST_ROWS: usize = 2_000;
/// So few that looking at all of them is quick, and so many that a long edge does not fill thousands of rows.
const EDGES_PER_ROW: usize = 8;

/// Finds which of many regions something touches, without looking at every edge. No region may overlap another.
#[derive(Debug, Clone)]
pub struct RegionMap {
    bottom: i64,
    height: i64,
    /// The edges that pass through each row, from the bottom.
    rows: Vec<Vec<Edge>>,
}

#[derive(Debug, Clone, Copy)]
struct Edge {
    region: usize,
    ends: [Point; 2],
}

impl RegionMap {
    pub fn new(regions: &[Region]) -> Self {
        let edges = regions.iter().enumerate();
        let edges = edges.flat_map(|(region, surface)| edges_of(surface).map(move |ends| Edge { region, ends }));
        let edges: Vec<Edge> = edges.collect();
        let bounds = Bounds::of(edges.iter().flat_map(|edge| edge.ends));
        let (bottom, top) = bounds.map_or((0, 0), |bounds| (bounds.min.y, bounds.max.y));
        let count = (edges.len() / EDGES_PER_ROW).clamp(1, MOST_ROWS);
        let mut map = Self { bottom, height: (top - bottom) / count as i64 + 1, rows: vec![Vec::new(); count] };
        for edge in edges {
            let [from, to] = edge.ends;
            let rows = map.row_at(from.y.min(to.y))..=map.row_at(from.y.max(to.y));
            map.rows[rows].iter_mut().for_each(|row| row.push(edge));
        }
        map
    }

    /// The region around this point. For a point on an edge both answers are possible.
    pub fn at(&self, point: Point) -> Option<usize> {
        // Of each region that a ray to the right leaves more often than it enters.
        let mut around: Vec<usize> = Vec::new();
        for edge in self.rows[self.row_at(point.y)].iter().filter(|edge| edge.is_right_of(point)) {
            match around.iter().position(|region| *region == edge.region) {
                Some(place) => drop(around.swap_remove(place)),
                None => around.push(edge.region),
            }
        }
        around.first().copied()
    }

    /// The regions that a point, a line or a polygon with this radius touches, in ascending order.
    pub fn touched_by(&self, core: &[Point], radius: i64) -> Vec<usize> {
        let Some(bounds) = Bounds::of(core.iter().copied()) else { return Vec::new() };
        let bounds = bounds.grown(radius + ROUNDING as i64);
        let mut touched: Vec<usize> = core.iter().filter_map(|point| self.at(*point)).collect();
        for edge in self.rows[self.row_at(bounds.min.y)..=self.row_at(bounds.max.y)].iter().flatten() {
            if !touched.contains(&edge.region) && edge.reaches(&bounds) && between(core, &edge.ends, radius) == 0.0 {
                touched.push(edge.region);
            }
        }
        touched.sort_unstable();
        touched.dedup();
        touched
    }

    /// The edges that reach into these bounds. A long one can come several times.
    pub fn edges_within(&self, bounds: Bounds) -> impl Iterator<Item = [Point; 2]> + Clone {
        let rows = &self.rows[self.row_at(bounds.min.y)..=self.row_at(bounds.max.y)];
        rows.iter().flatten().filter(move |edge| edge.reaches(&bounds)).map(|edge| edge.ends)
    }

    /// The nearest one for a height outside.
    fn row_at(&self, y: i64) -> usize {
        ((y - self.bottom) / self.height).clamp(0, self.rows.len() as i64 - 1) as usize
    }
}

impl Edge {
    fn is_right_of(&self, point: Point) -> bool {
        let [from, to] = self.ends;
        let (lower, upper) = if from.y < to.y { (from, to) } else { (to, from) };
        let (way, beside) = (upper - lower, point - lower);
        lower.y <= point.y
            && point.y < upper.y
            && i128::from(way.x) * i128::from(beside.y) > i128::from(way.y) * i128::from(beside.x)
    }

    fn reaches(&self, Bounds { min, max }: &Bounds) -> bool {
        let [from, to] = self.ends;
        from.x.max(to.x) >= min.x && from.x.min(to.x) <= max.x && from.y.max(to.y) >= min.y && from.y.min(to.y) <= max.y
    }
}

pub fn edges_of(region: &Region) -> impl Iterator<Item = [Point; 2]> {
    region.rings().flat_map(|ring| ring.iter().zip(ring.iter().cycle().skip(1)).map(|(from, to)| [*from, *to]))
}
