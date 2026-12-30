//! Where the inside of a block ends up in the drawing.

use crate::curve::Point;

/// Turns, scales, mirrors and moves the plane.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placed {
    /// Where one step to the right and one step up lead.
    axes: [Point; 2],
    origin: Point,
}

impl Placed {
    pub const AS_IT_IS: Self = Self { axes: [[1.0, 0.0], [0.0, 1.0]], origin: [0.0; 2] };
    pub const FROM_BELOW: Self = Self { axes: [[-1.0, 0.0], [0.0, 1.0]], origin: [0.0; 2] };

    pub fn moved(origin: Point) -> Self {
        Self { origin, ..Self::AS_IT_IS }
    }

    pub fn scaled([across, up]: [f64; 2]) -> Self {
        Self { axes: [[across, 0.0], [0.0, up]], origin: [0.0; 2] }
    }

    /// In radians, to the left.
    pub fn turned(by: f64) -> Self {
        let (sin, cos) = by.sin_cos();
        Self { axes: [[cos, sin], [-sin, cos]], origin: [0.0; 2] }
    }

    pub fn way(&self, [x, y]: Point) -> Point {
        let [right, up] = self.axes;
        [right[0] * x + up[0] * y, right[1] * x + up[1] * y]
    }

    pub fn point(&self, at: Point) -> Point {
        let [x, y] = self.way(at);
        [self.origin[0] + x, self.origin[1] + y]
    }

    /// Does `first`, and then this.
    pub fn after(&self, first: &Self) -> Self {
        Self { axes: first.axes.map(|axis| self.way(axis)), origin: self.point(first.origin) }
    }

    /// 1, or −1 if left and right are swapped.
    pub fn handedness(&self) -> f64 {
        let [right, up] = self.axes;
        if right[0] * up[1] - right[1] * up[0] < 0.0 { -1.0 } else { 1.0 }
    }

    /// Whether circles stay circles.
    pub fn keeps_shape(&self) -> bool {
        const ROUNDING: f64 = 1e-9;
        let [right, up] = self.axes;
        let size = right[0].hypot(right[1]);
        let along = right[0] * up[0] + right[1] * up[1];
        (size - up[0].hypot(up[1])).abs() <= ROUNDING * size && along.abs() <= ROUNDING * size * size
    }

    /// The largest number in it.
    pub fn largest(&self) -> f64 {
        self.axes.iter().chain([&self.origin]).flatten().fold(0.0, |largest: f64, number| largest.max(number.abs()))
    }
}
