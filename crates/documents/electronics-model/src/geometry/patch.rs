use super::{Frame, Point};

/// A surface: a point, a line or a closed polygon, grown by a radius on every side.
///
/// A disc is one point, a track is a line, a pad with rounded corners is a smaller rectangle. Copper, print and
/// holes are all made of these, so drawing, measuring and export agree without turning curves into corners.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Patch {
    /// One point, two, or the corners of a polygon that does not repeat its first corner at the end.
    pub core: Vec<Point>,
    /// In nanometres.
    pub radius: i64,
}

impl Patch {
    pub fn disc(center: Point, radius: i64) -> Self {
        Self { core: vec![center], radius }
    }

    pub fn line(from: Point, to: Point, width: i64) -> Self {
        let core = if from == to { vec![from] } else { vec![from, to] };
        Self { core, radius: width / 2 }
    }

    pub fn polygon(corners: Vec<Point>) -> Self {
        Self { core: corners, radius: 0 }
    }

    pub fn placed(&self, frame: &Frame) -> Self {
        Self { core: self.core.iter().map(|point| frame.point(*point)).collect(), radius: self.radius }
    }

    /// `by` must not be negative: a polygon cannot be shrunk by moving its corners alone.
    pub fn grown(mut self, by: i64) -> Self {
        debug_assert!(by >= 0);
        self.radius += by;
        self
    }

    pub fn bounds(&self) -> Option<Bounds> {
        Bounds::of(self.core.iter().copied()).map(|bounds| bounds.grown(self.radius))
    }
}

/// An upright rectangle around something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bounds {
    pub min: Point,
    pub max: Point,
}

impl Bounds {
    pub fn of(points: impl IntoIterator<Item = Point>) -> Option<Self> {
        points.into_iter().map(|point| Self { min: point, max: point }).reduce(Self::and)
    }

    pub fn around(patches: &[Patch]) -> Option<Self> {
        patches.iter().filter_map(Patch::bounds).reduce(Self::and)
    }

    pub fn and(self, other: Self) -> Self {
        Self {
            min: Point::nm(self.min.x.min(other.min.x), self.min.y.min(other.min.y)),
            max: Point::nm(self.max.x.max(other.max.x), self.max.y.max(other.max.y)),
        }
    }

    pub fn grown(self, by: i64) -> Self {
        Self { min: self.min - Point::nm(by, by), max: self.max + Point::nm(by, by) }
    }

    /// Whether they share more than a border.
    pub fn overlaps(&self, other: &Self) -> bool {
        self.min.x < other.max.x && other.min.x < self.max.x && self.min.y < other.max.y && other.min.y < self.max.y
    }

    pub fn contains(&self, point: Point) -> bool {
        (self.min.x..=self.max.x).contains(&point.x) && (self.min.y..=self.max.y).contains(&point.y)
    }

    pub fn width(&self) -> i64 {
        self.max.x - self.min.x
    }

    pub fn height(&self) -> i64 {
        self.max.y - self.min.y
    }

    pub fn center(&self) -> Point {
        Point::nm((self.min.x + self.max.x) / 2, (self.min.y + self.max.y) / 2)
    }

    pub fn corners(&self) -> [Point; 4] {
        [self.min, Point::nm(self.max.x, self.min.y), self.max, Point::nm(self.min.x, self.max.y)]
    }
}
