use allsmith_doc_model::Point2;

/// An upright rectangle around something.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    pub min: Point2,
    pub max: Point2,
}

impl Bounds {
    pub fn around(a: Point2, b: Point2) -> Self {
        Self { min: [a[0].min(b[0]), a[1].min(b[1])], max: [a[0].max(b[0]), a[1].max(b[1])] }
    }

    pub fn and(self, other: Self) -> Self {
        Self { min: Self::around(self.min, other.min).min, max: Self::around(self.max, other.max).max }
    }

    pub fn grown(self, by: f64) -> Self {
        Self { min: self.min.map(|low| low - by), max: self.max.map(|high| high + by) }
    }

    pub fn meets(&self, other: &Self) -> bool {
        (0..2).all(|axis| self.min[axis] <= other.max[axis] && other.min[axis] <= self.max[axis])
    }

    pub fn contains(&self, point: Point2) -> bool {
        (0..2).all(|axis| (self.min[axis]..=self.max[axis]).contains(&point[axis]))
    }
}
