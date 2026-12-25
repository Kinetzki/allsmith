use std::sync::Arc;

use allsmith_electronics_model::{Bounds, Point};
use allsmith_electronics_state::FilledArea;

use crate::region_map::{RegionMap, edges_of};

/// Between the places on the edge of a piece where a line to it can end, 1 mm.
const LEAST_STEP: f64 = 1e6;
/// More would make the search for the shortest line slow.
const MOST_PLACES: f64 = 1_000.0;

/// The copper of an area on one layer.
#[derive(Debug)]
pub struct AreaCopper {
    pub filled: Arc<FilledArea>,
    map: RegionMap,
    bounds: Option<Bounds>,
}

impl AreaCopper {
    pub fn new(filled: &Arc<FilledArea>) -> Self {
        let bounds = Bounds::of(filled.pieces.iter().flat_map(|piece| &piece.outline).copied());
        Self { filled: Arc::clone(filled), map: RegionMap::new(&filled.pieces), bounds }
    }

    /// Whether something within these bounds could touch it.
    pub fn reaches(&self, other: Bounds) -> bool {
        self.bounds.is_some_and(|own| own.grown(1).overlaps(&other.grown(1)))
    }

    pub fn contains(&self, point: Point) -> bool {
        self.bounds.is_some_and(|bounds| bounds.contains(point)) && self.map.at(point).is_some()
    }

    /// The pieces that a point, a line or a polygon with this radius touches.
    pub fn touched_by(&self, core: &[Point], radius: i64) -> Vec<usize> {
        self.map.touched_by(core, radius)
    }

    /// Pairs of a piece of this area and one of the other that touch.
    pub fn touches(&self, other: &Self) -> Vec<(usize, usize)> {
        let mut pairs = Vec::new();
        for (piece, region) in self.filled.pieces.iter().enumerate() {
            for ends in edges_of(region).filter(|ends| Bounds::of(*ends).is_some_and(|edge| other.reaches(edge))) {
                pairs.extend(other.touched_by(&ends, 0).into_iter().map(|found| (piece, found)));
            }
        }
        // A piece can also lie within one of this area without coming near its edge.
        let corners = other.filled.pieces.iter().map(|region| region.outline.first());
        let within = corners.enumerate().filter_map(|(found, corner)| Some((self.map.at(*corner?)?, found)));
        pairs.extend(within);
        pairs
    }

    /// Places all along the edge of a piece.
    pub fn places(&self, piece: usize) -> impl Iterator<Item = Point> {
        let region = &self.filled.pieces[piece];
        let length: f64 = edges_of(region).map(|[from, to]| from.distance(to)).sum();
        let step = (length / MOST_PLACES).max(LEAST_STEP);
        edges_of(region).scan(0.0, move |left, edge| Some(along(left, step, edge))).flatten()
    }
}

/// Those on one edge. `left` is the way that is left to the next one.
fn along(left: &mut f64, step: f64, [from, to]: [Point; 2]) -> Vec<Point> {
    let way = to - from;
    let length = from.distance(to);
    let mut places = Vec::new();
    while *left < length {
        let part = *left / length;
        places.push(from + Point::nm((way.x as f64 * part).round() as i64, (way.y as f64 * part).round() as i64));
        *left += step;
    }
    *left -= length;
    places
}
