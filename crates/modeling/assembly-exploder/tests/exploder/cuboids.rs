//! Parts made of cuboids, for which a test can tell by itself whether they lie in each other.

use std::array;

use allsmith_doc_model::Point3;

use crate::solids::{Part, block, drilled};

/// Along each axis, to see how much room two cuboids share.
const POINTS: usize = 24;

#[derive(Clone, Copy)]
pub struct Cuboid {
    pub low: Point3,
    pub high: Point3,
    /// The radius of a hole from top to bottom through the middle, or 0.
    pub hole: f64,
}

impl Cuboid {
    pub fn new(low: Point3, high: Point3) -> Self {
        Self { low, high, hole: 0.0 }
    }

    pub fn moved(&self, by: Point3) -> Self {
        let moved = |corner: Point3| array::from_fn(|axis| corner[axis] + by[axis]);
        Self { low: moved(self.low), high: moved(self.high), hole: self.hole }
    }

    fn size(&self) -> Point3 {
        array::from_fn(|axis| self.high[axis] - self.low[axis])
    }

    fn volume(&self) -> f64 {
        self.size().iter().product()
    }

    fn part(&self) -> Part {
        let [width, depth, height] = self.size();
        let [x, y, _] = self.middle();
        let around = if self.hole > 0.0 {
            drilled([width, depth], [0.0, height], self.hole)
        } else {
            block([width, depth], [0.0, height])
        };
        around.at([x, y, self.low[2]])
    }

    fn middle(&self) -> Point3 {
        array::from_fn(|axis| (self.low[axis] + self.high[axis]) / 2.0)
    }

    fn is_open_at(&self, [x, y, _]: Point3) -> bool {
        let [middle_x, middle_y, _] = self.middle();
        (x - middle_x).hypot(y - middle_y) < self.hole
    }

    /// In cubic millimetres.
    fn shared(&self, other: &Self) -> f64 {
        let low: Point3 = array::from_fn(|axis| self.low[axis].max(other.low[axis]));
        let high: Point3 = array::from_fn(|axis| self.high[axis].min(other.high[axis]));
        if (0..3).any(|axis| high[axis] <= low[axis]) {
            return 0.0;
        }
        let along =
            |axis: usize, point: usize| low[axis] + (high[axis] - low[axis]) * (point as f64 + 0.5) / POINTS as f64;
        // The holes go from top to bottom, so all heights are alike.
        let points = (0..POINTS * POINTS).map(|point| [along(0, point / POINTS), along(1, point % POINTS), low[2]]);
        let solid = points.filter(|point| !self.is_open_at(*point) && !other.is_open_at(*point)).count();
        Self::new(low, high).volume() * solid as f64 / (POINTS * POINTS) as f64
    }
}

pub fn part(cuboids: &[Cuboid]) -> Part {
    let mut parts = cuboids.iter().map(Cuboid::part);
    let first = parts.next().unwrap();
    parts.fold(first, |all, next| all.and(&next))
}

/// The area on which one part lies on another one.
pub fn area_between(low: &[Cuboid], high: &[Cuboid]) -> f64 {
    const DEEP: f64 = 0.01;
    let sunk = high.iter().map(|cuboid| cuboid.moved([0.0, 0.0, -DEEP]));
    sunk.flat_map(|high| low.iter().map(move |low| (low, high)))
        .filter(|(low, high)| high.low[2] > low.low[2] && (low.high[2] - high.low[2] - DEEP).abs() < 1e-6)
        .map(|(low, high)| low.shared(&high) / DEEP)
        .sum()
}

pub fn extent(parts: &[Vec<Cuboid>]) -> f64 {
    let along = |axis: usize| {
        let ends = parts.iter().flatten().map(|cuboid| (cuboid.low[axis], cuboid.high[axis]));
        let (low, high) = ends.fold((f64::MAX, f64::MIN), |all, one| (all.0.min(one.0), all.1.max(one.1)));
        high - low
    };
    (0..3).map(along).fold(0.0, f64::max)
}

/// The largest share of a part that lies in another one, after all have gone their ways.
pub fn deepest(parts: &[Vec<Cuboid>], ways: &[Point3]) -> f64 {
    let gone = |part: usize| parts[part].iter().map(move |cuboid| cuboid.moved(ways[part])).collect::<Vec<_>>();
    let gone: Vec<Vec<Cuboid>> = (0..parts.len()).map(gone).collect();
    let volume = |part: &[Cuboid]| part.iter().map(Cuboid::volume).sum::<f64>();
    let shared = |a: &[Cuboid], b: &[Cuboid]| {
        let shared: f64 = a.iter().flat_map(|one| b.iter().map(move |other| one.shared(other))).sum();
        shared / volume(a).min(volume(b))
    };
    let pairs = gone.iter().enumerate().flat_map(|(at, a)| gone[at + 1..].iter().map(move |b| shared(a, b)));
    pairs.fold(0.0, f64::max)
}
