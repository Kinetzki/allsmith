use super::Point;

/// A surface with holes in it. No line of it crosses another.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Region {
    /// Counterclockwise, without repeating the first corner.
    pub outline: Vec<Point>,
    /// Clockwise.
    pub holes: Vec<Vec<Point>>,
}

impl Region {
    pub fn rings(&self) -> impl Iterator<Item = &[Point]> + Clone {
        std::iter::once(&self.outline).chain(&self.holes).map(Vec::as_slice)
    }

    /// In square millimetres.
    pub fn area(&self) -> f64 {
        self.rings().map(signed_area).sum::<f64>() / 1e12
    }
}

/// In square nanometres, above zero for a ring that runs counterclockwise.
fn signed_area(ring: &[Point]) -> f64 {
    let next = ring.iter().cycle().skip(1);
    let cross = |a: &Point, b: &Point| i128::from(a.x) * i128::from(b.y) - i128::from(b.x) * i128::from(a.y);
    ring.iter().zip(next).map(|(a, b)| cross(a, b)).sum::<i128>() as f64 / 2.0
}
