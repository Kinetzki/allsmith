use glam::{DMat4, DVec3, DVec4};

use super::{Bounds, Sight};

/// Where a view is cut open: the factors for x, y, z and 1 that add up to how far a point lies in front of the cut.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Plane(DVec4);

/// What a cut leaves of something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Rest {
    Whole,
    Cut,
    Nothing,
}

impl Plane {
    /// What rises no further than this above the plane only touches it, in millimetres.
    pub const MARGIN: f64 = 2e-3;

    /// Everything further along `normal` than `distance` is cut away. Nothing for a normal without a direction.
    pub fn new(normal: DVec3, distance: f64) -> Option<Self> {
        let normal = normal.try_normalize().filter(|_| distance.is_finite())?;
        // It lies half the margin deeper, so that a face at this very place is on one side of it in every pixel,
        // however the graphics device rounds.
        Some(Self(normal.extend(Self::MARGIN / 2.0 - distance)))
    }

    /// The same plane for the points of the space that `to_world` leads out of.
    pub fn seen_from(&self, to_world: &DMat4) -> Self {
        Self(to_world.transpose() * self.0)
    }

    pub fn factors(&self) -> [f32; 4] {
        self.0.as_vec4().to_array()
    }

    pub fn rest_of(&self, Bounds { min, max }: &Bounds) -> Rest {
        let [lowest, highest] = self.heights(*min, *max);
        if lowest >= 0.0 {
            Rest::Nothing
        } else if highest <= Self::MARGIN {
            Rest::Whole
        } else {
            Rest::Cut
        }
    }

    /// Whether the plane goes through a box.
    pub fn meets(&self, Bounds { min, max }: &Bounds) -> bool {
        let [lowest, highest] = self.heights(*min, *max);
        lowest <= 0.0 && highest >= 0.0
    }

    /// The part of a line of sight that lies behind the plane.
    pub fn opened(&self, sight: &Sight) -> Option<Sight> {
        let start = self.height(sight.origin);
        let rise = self.0.truncate().dot(sight.direction);
        let meets = -start / rise;
        let (near, far) = if rise < 0.0 {
            (sight.near.max(meets), sight.far)
        } else if rise > 0.0 {
            (sight.near, sight.far.min(meets))
        } else if start <= 0.0 {
            (sight.near, sight.far)
        } else {
            return None;
        };
        (near <= far).then_some(Sight { near, far, ..*sight })
    }

    /// What is drawn of an edge, which is all of it when it only touches the plane.
    pub fn trimmed(&self, [start, end]: [DVec3; 2]) -> Option<[DVec3; 2]> {
        let [from, to] = [start, end].map(|point| self.height(point) - Self::MARGIN);
        let meets = || start.lerp(end, from / (from - to));
        match (from > 0.0, to > 0.0) {
            (true, true) => None,
            (true, false) => Some([meets(), end]),
            (false, true) => Some([start, meets()]),
            (false, false) => Some([start, end]),
        }
    }

    /// The line in which the plane goes through a triangle.
    pub fn line_in(&self, corners: [DVec3; 3]) -> Option<[DVec3; 2]> {
        let heights = corners.map(|corner| self.height(corner));
        let [a, b, c] = heights.map(|height| height > 0.0);
        // The corner that has a side of the plane to itself.
        let lone = match (a == b, b == c) {
            (true, true) => return None,
            (true, false) => 2,
            (false, true) => 0,
            (false, false) => 1,
        };
        let [start, end] = [1, 2].map(|step| {
            let other = (lone + step) % 3;
            corners[lone].lerp(corners[other], heights[lone] / (heights[lone] - heights[other]))
        });
        (start != end).then_some([start, end])
    }

    fn height(&self, point: DVec3) -> f64 {
        self.0.dot(point.extend(1.0))
    }

    /// How far above the plane the lowest and the highest point of a box lie.
    fn heights(&self, min: DVec3, max: DVec3) -> [f64; 2] {
        let middle = self.height((min + max) / 2.0);
        let reach = self.0.truncate().abs().dot((max - min) / 2.0);
        [middle - reach, middle + reach]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cuts away what is higher than this.
    fn level(height: f64) -> Plane {
        Plane::new(DVec3::Z * 7.0, height).unwrap()
    }

    fn close(a: DVec3, b: [f64; 3]) -> bool {
        a.distance(DVec3::from_array(b)) <= Plane::MARGIN
    }

    #[test]
    fn a_box_that_touches_the_plane_is_whole_or_gone() {
        let cube = Bounds { min: DVec3::ZERO, max: DVec3::splat(10.0) };
        let cases =
            [(12.0, Rest::Whole), (10.0, Rest::Whole), (9.9, Rest::Cut), (0.1, Rest::Cut), (0.0, Rest::Nothing)];
        for (height, expected) in cases {
            assert_eq!(level(height).rest_of(&cube), expected, "at {height}");
        }
        // Standing on an edge, the cube is higher.
        let turned = DMat4::from_rotation_x(std::f64::consts::FRAC_PI_4);
        assert_eq!(level(12.0).seen_from(&turned).rest_of(&cube), Rest::Cut);
        assert_eq!(level(14.2).seen_from(&turned).rest_of(&cube), Rest::Whole);
    }

    #[test]
    fn a_plane_needs_a_direction_and_a_place() {
        for (normal, distance) in [(DVec3::ZERO, 1.0), (DVec3::splat(f64::NAN), 1.0), (DVec3::X, f64::INFINITY)] {
            assert_eq!(Plane::new(normal, distance), None, "{normal}, {distance}");
        }
    }

    #[test]
    fn a_line_of_sight_begins_or_ends_at_the_plane() {
        let looking = |direction: DVec3| Sight { origin: DVec3::Z * 50.0, direction, near: 10.0, far: 100.0 };
        let range = |height: f64, direction: DVec3| {
            level(height).opened(&looking(direction)).map(|sight| [sight.near, sight.far].map(f64::round))
        };
        assert_eq!(range(20.0, DVec3::NEG_Z), Some([30.0, 100.0]), "down through it");
        assert_eq!(range(45.0, DVec3::NEG_Z), Some([10.0, 100.0]), "down from below it");
        assert_eq!(range(-80.0, DVec3::NEG_Z), None, "it ends before");
        assert_eq!(range(90.0, DVec3::Z), Some([10.0, 40.0]), "up from below it");
        assert_eq!(range(20.0, DVec3::X), None, "along it, above");
        assert_eq!(range(60.0, DVec3::X), Some([10.0, 100.0]), "along it, below");
    }

    #[test]
    fn an_edge_ends_at_the_plane_and_stays_when_it_lies_in_it() {
        let edge = [DVec3::new(0.0, 0.0, 0.0), DVec3::new(10.0, 0.0, 10.0)];
        let [start, end] = level(4.0).trimmed(edge).unwrap();
        assert!(close(start, [0.0; 3]) && close(end, [4.0, 0.0, 4.0]), "{start} to {end}");
        let [start, end] = level(4.0).trimmed([edge[1], edge[0]]).unwrap();
        assert!(close(start, [4.0, 0.0, 4.0]) && close(end, [0.0; 3]), "{start} to {end}");
        assert_eq!(level(-1.0).trimmed(edge), None);
        let flat = [DVec3::Z * 4.0, DVec3::new(5.0, 0.0, 4.0)];
        assert_eq!(level(4.0).trimmed(flat), Some(flat));
    }

    #[test]
    fn a_triangle_is_met_in_a_line_from_side_to_side() {
        let triangle = [[0.0, 0.0, 0.0], [8.0, 0.0, 0.0], [0.0, 0.0, 8.0]].map(DVec3::from_array);
        for turn in 0..3 {
            let corners = [0, 1, 2].map(|corner| triangle[(corner + turn) % 3]);
            let mut ends = level(2.0).line_in(corners).unwrap();
            ends.sort_by(|a, b| a.x.total_cmp(&b.x));
            assert!(close(ends[0], [0.0, 0.0, 2.0]) && close(ends[1], [6.0, 0.0, 2.0]), "{ends:?}");
        }
        assert_eq!(level(9.0).line_in(triangle), None);
        assert_eq!(level(-1.0).line_in(triangle), None);
    }
}
