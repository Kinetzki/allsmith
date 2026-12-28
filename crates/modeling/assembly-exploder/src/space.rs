//! The space in which parts are looked at.

use glam::{DMat3, DVec3};

/// A direction, which is Z in this space, and two others across it.
pub struct Frame {
    to_frame: DMat3,
}

impl Frame {
    /// `direction` has length 1.
    pub fn along(direction: DVec3) -> Self {
        let (x, y) = direction.any_orthonormal_pair();
        Self { to_frame: DMat3::from_cols(x, y, direction).transpose() }
    }

    pub fn direction(&self) -> DVec3 {
        self.to_frame.row(2)
    }

    pub fn across(&self) -> [DVec3; 2] {
        [self.to_frame.row(0), self.to_frame.row(1)]
    }

    pub fn turned(&self, way: DVec3) -> DVec3 {
        self.to_frame * way
    }

    /// Turns what is turned like this.
    pub fn turn(&self, turn: DMat3) -> DMat3 {
        self.to_frame * turn
    }
}

/// The box around something.
#[derive(Clone, Copy)]
pub struct Bounds {
    pub low: DVec3,
    pub high: DVec3,
}

impl Bounds {
    pub fn and(self, other: Self) -> Self {
        Self { low: self.low.min(other.low), high: self.high.max(other.high) }
    }

    pub fn moved(&self, by: DVec3) -> Self {
        Self { low: self.low + by, high: self.high + by }
    }

    /// How much two boxes share along each axis. Below 0 it is how far they are apart.
    pub fn shared(&self, other: &Self) -> DVec3 {
        self.high.min(other.high) - self.low.max(other.low)
    }

    pub fn size(&self) -> DVec3 {
        self.high - self.low
    }

    pub fn middle(&self) -> DVec3 {
        (self.low + self.high) / 2.0
    }

    pub fn volume(&self) -> f64 {
        self.size().element_product()
    }

    /// The area seen along Z.
    pub fn outline(&self) -> f64 {
        self.size().truncate().element_product()
    }
}
