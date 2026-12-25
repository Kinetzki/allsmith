use allsmith_copper_geometry::RegionMap;
use allsmith_electronics_model::{Bounds, Patch, Point, Region};

use crate::{
    ground::{SNAP, TOLERANCE},
    lines::lines,
    nearest::Nearest,
    overlap::overlap,
};

/// Between the edge of a board and the end of what is looked at around it.
const FRAME: i64 = 1_000_000;

/// A part of a board that something has to stay out of or keep away from.
pub struct OffLimits {
    rings: Vec<Vec<Point>>,
    map: RegionMap,
    bounds: Bounds,
    is_outside: bool,
}

impl OffLimits {
    /// What lies in an odd number of these rings. None when there are none.
    pub fn within(rings: Vec<Vec<Point>>) -> Option<Self> {
        let bounds = Bounds::of(rings.iter().flatten().copied())?;
        let map = RegionMap::new(&[Region { outline: Vec::new(), holes: rings.clone() }]);
        Some(Self { rings, map, bounds, is_outside: false })
    }

    /// Everything around a board, and its cutouts.
    pub fn outside(edge: &[Point], cutouts: &[Vec<Point>]) -> Option<Self> {
        let frame = Bounds::of(edge.iter().copied())?.grown(FRAME);
        let borders = std::iter::once(edge.to_vec()).chain(cutouts.iter().cloned());
        let within = Self::within(borders.chain([frame.corners().to_vec()]).collect())?;
        Some(Self { is_outside: true, ..within })
    }

    pub fn bounds(&self) -> Bounds {
        self.bounds
    }

    pub fn rings(&self) -> &[Vec<Point>] {
        &self.rings
    }

    /// Whether the patch comes nearer than this. With a distance of zero it may touch, but not reach in.
    pub fn is_too_near(&self, patch: &Patch, distance: i64) -> bool {
        if self.reaches_beyond(patch) {
            return true;
        }
        let radius = patch.radius + distance - TOLERANCE - SNAP;
        if radius >= 0 || patch.core.len() < 3 {
            return !self.map.touched_by(&patch.core, radius.max(0)).is_empty();
        }
        // The corners of a polygon cannot be drawn back like the round border of everything else.
        !self.map.touched_by(&patch.core, 0).is_empty()
            && overlap(std::slice::from_ref(&patch.core), &self.rings)
                .is_some_and(|shared| shared.thickness > TOLERANCE as f64)
    }

    /// How close a patch comes to the border, and where. Zero when it reaches in or lies within.
    pub fn distance(&self, patch: &Patch) -> Option<(f64, Point)> {
        let nearest = self.nearest_border(patch)?;
        match patch.core.first() {
            Some(corner) if self.contains(*corner) => Some((0.0, *corner)),
            _ => Some((nearest.own.distance(nearest.other), nearest.middle())),
        }
    }

    /// Whether a part of the patch lies on each side of the border.
    pub fn is_crossed_by(&self, patch: &Patch) -> bool {
        self.nearest_border(patch).is_some_and(|nearest| nearest.own == nearest.other)
    }

    pub fn contains(&self, point: Point) -> bool {
        self.map.at(point).is_some() || self.is_outside && !self.bounds.contains(point)
    }

    fn nearest_border(&self, patch: &Patch) -> Option<Nearest> {
        let borders = self.rings.len() - usize::from(self.is_outside);
        Nearest::to_lines(patch, self.rings[..borders].iter().flat_map(|ring| lines(ring)))
    }

    fn reaches_beyond(&self, patch: &Patch) -> bool {
        let is_beyond = |bounds: Bounds| bounds.corners().iter().any(|corner| !self.bounds.contains(*corner));
        self.is_outside && patch.bounds().is_some_and(is_beyond)
    }
}
