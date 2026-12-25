use allsmith_electronics_model::{Bounds, Point};

/// Wires that touch each other on one straight line, taken as one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Run {
    /// The left end, or the lower one of an upright run. Along the run, points grow in the order of `Point`.
    from: Point,
    to: Point,
}

impl Run {
    /// None for a wire without a length.
    fn between((a, b): (Point, Point)) -> Option<Self> {
        (a != b).then(|| Self { from: a.min(b), to: a.max(b) })
    }

    /// Above 0 on the left of its line, 0 on it.
    fn side(&self, point: Point) -> i128 {
        cross(self.to - self.from, point - self.from)
    }

    pub fn holds(&self, point: Point) -> bool {
        (self.from..=self.to).contains(&point) && self.side(point) == 0
    }

    pub fn ends_at(&self, point: Point) -> bool {
        point == self.from || point == self.to
    }

    pub fn bounds(&self) -> Bounds {
        let (low, high) = (self.from.y.min(self.to.y), self.from.y.max(self.to.y));
        Bounds { min: Point::nm(self.from.x, low), max: Point::nm(self.to.x, high) }
    }

    /// Whether its line has points in the window.
    pub fn passes(&self, window: &Bounds) -> bool {
        let rises = self.to.y >= self.from.y;
        let (Point { x: left, y: low }, Point { x: right, y: high }) = (window.min, window.max);
        let (above, below) = if rises { (left, right) } else { (right, left) };
        self.side(Point::nm(above, high)) >= 0 && self.side(Point::nm(below, low)) <= 0
    }

    /// The same for all pieces of one line: its direction in the smallest whole numbers, and its distance from the
    /// origin in a unit that depends on the direction.
    fn line(&self) -> (Point, i128) {
        let along = self.to - self.from;
        let (mut divisor, mut rest) = (along.x, along.y);
        while rest != 0 {
            (divisor, rest) = (rest, divisor % rest);
        }
        let direction = Point::nm(along.x / divisor.abs(), along.y / divisor.abs());
        (direction, cross(direction, self.from))
    }
}

fn cross(a: Point, b: Point) -> i128 {
    i128::from(a.x) * i128::from(b.y) - i128::from(a.y) * i128::from(b.x)
}

pub fn runs(wires: &[(Point, Point)]) -> Vec<Run> {
    let mut pieces: Vec<_> = wires.iter().filter_map(|wire| Run::between(*wire)).map(|run| (run.line(), run)).collect();
    pieces.sort_unstable();
    let mut runs: Vec<((Point, i128), Run)> = Vec::new();
    for (line, piece) in pieces {
        match runs.last_mut() {
            Some((before, run)) if *before == line && piece.from <= run.to => run.to = run.to.max(piece.to),
            _ => runs.push((line, piece)),
        }
    }
    runs.into_iter().map(|(_, run)| run).collect()
}
