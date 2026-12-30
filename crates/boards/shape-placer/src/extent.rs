//! Upright rectangles, in millimetres.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Extent {
    pub low: [f64; 2],
    pub high: [f64; 2],
}

impl Extent {
    pub fn at(point: [f64; 2]) -> Self {
        Self { low: point, high: point }
    }

    pub fn around(points: impl IntoIterator<Item = [f64; 2]>) -> Option<Self> {
        points.into_iter().map(Self::at).reduce(Self::and)
    }

    pub fn and(self, other: Self) -> Self {
        Self {
            low: [0, 1].map(|axis| self.low[axis].min(other.low[axis])),
            high: [0, 1].map(|axis| self.high[axis].max(other.high[axis])),
        }
    }

    pub fn middle(&self) -> [f64; 2] {
        [0, 1].map(|axis| self.low[axis].midpoint(self.high[axis]))
    }

    pub fn moved(&self, way: [f64; 2]) -> Self {
        Self { low: moved(self.low, way), high: moved(self.high, way) }
    }

    /// As it is seen from the other side of the board.
    pub fn mirrored(&self) -> Self {
        Self { low: [-self.high[0], self.low[1]], high: [-self.low[0], self.high[1]] }
    }

    pub fn size(&self) -> [f64; 2] {
        [0, 1].map(|axis| self.high[axis] - self.low[axis])
    }

    pub fn widened(&self, by: f64) -> Self {
        Self { low: self.low.map(|side| side - by), high: self.high.map(|side| side + by) }
    }

    pub fn area(&self) -> f64 {
        self.size().iter().map(|side| side.max(0.0)).product()
    }

    /// Of what lies in both.
    pub fn shared_area(&self, other: &Self) -> f64 {
        let both = Self {
            low: [0, 1].map(|axis| self.low[axis].max(other.low[axis])),
            high: [0, 1].map(|axis| self.high[axis].min(other.high[axis])),
        };
        both.area()
    }

    /// What lies in both, as a part of what lies in either.
    pub fn shared_with(&self, other: &Self) -> f64 {
        let both = self.shared_area(other);
        let either = self.area() + other.area() - both;
        if either > 0.0 { both / either } else { 0.0 }
    }
}

pub fn moved(at: [f64; 2], way: [f64; 2]) -> [f64; 2] {
    [at[0] + way[0], at[1] + way[1]]
}
