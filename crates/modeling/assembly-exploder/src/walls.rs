//! Walls on two opposite sides of a part, such as those of the case that a board lies in (A466).

use std::ops::Range;

use crate::{
    scale::Scale,
    seen::{Relief, Seen},
    space::Bounds,
};

/// Across the side of a part, or across the walls when these are shorter.
const LANES: usize = 9;
/// What stands beside it on fewer lanes than these is no wall.
const LANES_OF_WALL: usize = 5;

/// From where to where walls reach, along the lines.
#[derive(Clone, Copy)]
pub struct Walls {
    pub low: f64,
    pub high: f64,
}

impl Walls {
    fn and(self, other: Self) -> Self {
        Self { low: self.low.min(other.low), high: self.high.max(other.high) }
    }
}

/// What a part has to go over, or under, to leave the walls of `outer`. It can stick out between them. Of two walls
/// opposite each other the lower one counts, because the part can leave over that one.
pub fn walls_around(part: &Bounds, outer: &Seen, scale: Scale) -> Option<Walls> {
    let stands_beside = |low: f64, high: f64| high > part.low.z + scale.finest() && low < part.high.z - scale.finest();
    let shared = part.shared(&outer.bounds);
    let fits_between = |axis: &usize| part.size()[*axis] - shared[*axis] <= scale.finest();
    let axes = [0, 1].into_iter().filter(fits_between);
    if axes.clone().next().is_none() || !stands_beside(outer.bounds.low.z, outer.bounds.high.z) {
        return None;
    }
    let Relief { raster, crossings } = outer.coarse(scale);
    let wall = |line: usize| {
        let [low, high] = [crossings.low[line], crossings.high[line]].map(f64::from);
        stands_beside(low, high).then_some(Walls { low, high })
    };
    let side = |axis: usize, places: Range<usize>| {
        let across = 1 - axis;
        let shorter = if part.size()[across] <= outer.bounds.size()[across] { part } else { &outer.bounds };
        let lane = |number: usize| {
            let at = shorter.low[across] + (number as f64 + 0.5) / LANES as f64 * shorter.size()[across];
            let is_beside = |one: &Bounds| (one.low[across]..=one.high[across]).contains(&at);
            let lane = (is_beside(part) && is_beside(&outer.bounds)).then(|| raster.nearest(across, at))?;
            places.clone().filter_map(|place| wall(raster.line(axis, place, lane))).reduce(Walls::and)
        };
        let walls: Vec<Walls> = (0..LANES).filter_map(lane).collect();
        if walls.len() < LANES_OF_WALL { None } else { walls.into_iter().reduce(Walls::and) }
    };
    let opposite = |axis: usize| {
        let one = side(axis, raster.between(axis, f64::NEG_INFINITY, part.low[axis]))?;
        let other = side(axis, raster.between(axis, part.high[axis], f64::INFINITY))?;
        Some(Walls { low: one.low.max(other.low), high: one.high.min(other.high) })
    };
    axes.filter_map(opposite).reduce(Walls::and)
}
