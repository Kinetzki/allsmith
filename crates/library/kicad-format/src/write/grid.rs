//! How places in our documents become places in one of KiCad's files.

use allsmith_electronics_model::{Length, Point};

/// KiCad's y points down, except in symbols, and its editors differ in how fine they count.
#[derive(Debug, Clone, Copy)]
pub(super) struct Grid {
    /// In nanometres.
    step: i64,
    /// Where our origin lies, as KiCad counts.
    origin: Point,
    /// 1 where y points up as ours does, otherwise -1.
    up: i64,
}

impl Grid {
    pub const FOOTPRINT: Self = Self { step: 1, origin: Point::ORIGIN, up: -1 };
    pub const SYMBOL: Self = Self { step: 100, origin: Point::ORIGIN, up: 1 };

    /// `origin` is the place of ours on KiCad's sheet, with y pointing down.
    pub fn board(origin: Point) -> Self {
        Self { origin, ..Self::FOOTPRINT }
    }

    /// `upper_edge` is how high the edge lies from which KiCad counts down.
    pub fn page(upper_edge: Length) -> Self {
        Self { step: Self::SYMBOL.step, origin: Point::nm(0, upper_edge.nm()), up: -1 }
    }

    pub fn step(self) -> Length {
        Length::from_nm(self.step)
    }

    /// The nearest length that KiCad can hold.
    pub fn length(self, length: Length) -> Length {
        Length::from_nm(self.rounded(length.nm()))
    }

    /// The nearest place that KiCad can hold, and whether it is the one that was asked for.
    pub fn place(self, point: Point) -> (Point, bool) {
        let exact = self.origin + Point::nm(point.x, self.up * point.y);
        let place = Point::nm(self.rounded(exact.x), self.rounded(exact.y));
        (place, place == exact)
    }

    fn rounded(self, nm: i64) -> i64 {
        let half = self.step / 2 * nm.signum();
        (nm + half) / self.step * self.step
    }
}
