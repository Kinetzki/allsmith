use std::f64::consts::{FRAC_PI_2, TAU};

/// In millimetres.
pub type Point = [f64; 2];

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Curve {
    Line {
        start: Point,
        end: Point,
    },
    /// Runs counter-clockwise.
    Arc {
        center: Point,
        start: Point,
        end: Point,
    },
    Circle {
        center: Point,
        radius: f64,
    },
}

impl Curve {
    /// Both ends, and where a round one turns back.
    pub(crate) fn outermost(&self) -> Vec<Point> {
        match *self {
            Self::Line { start, end } => vec![start, end],
            Self::Circle { center: [x, y], radius } => vec![[x - radius, y - radius], [x + radius, y + radius]],
            Self::Arc { center, start, end } => {
                let (first, turn) = (angle(way(center, start)), turn(center, start, end));
                let radius = distance(center, start);
                let quarters = (0..4).map(|quarter| f64::from(quarter) * FRAC_PI_2);
                let passed = quarters.filter(|to| (to - first).rem_euclid(TAU) < turn);
                let turning = passed.map(|to| [center[0] + radius * to.cos(), center[1] + radius * to.sin()]);
                [start, end].into_iter().chain(turning).collect()
            }
        }
    }
}

/// The lowest and the highest corner of all that is drawn.
pub(crate) fn corners<'a>(curves: impl IntoIterator<Item = &'a Curve>) -> Option<[Point; 2]> {
    curves.into_iter().flat_map(Curve::outermost).fold(None, |corners: Option<[Point; 2]>, point| {
        let [low, high] = corners.unwrap_or([point; 2]);
        Some([[0, 1].map(|axis| low[axis].min(point[axis])), [0, 1].map(|axis| high[axis].max(point[axis]))])
    })
}

/// A line or an arc, as a polyline in DXF has them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Piece {
    pub start: Point,
    pub end: Point,
    /// How far an arc gets away from the line between its ends, as a share of half of that line, and positive if it
    /// turns to the left. So 0 is a line and 1 a half circle. It is the tangent of a quarter of the turn.
    pub bulge: f64,
}

impl Piece {
    pub fn line(start: Point, end: Point) -> Self {
        Self { start, end, bulge: 0.0 }
    }

    /// Turns by `turn` radians, to the left if that is positive.
    pub fn arc(start: Point, end: Point, turn: f64) -> Self {
        Self { start, end, bulge: (turn / 4.0).tan() }
    }

    /// None for a circle, which has no ends.
    pub fn of(curve: &Curve) -> Option<Self> {
        match *curve {
            Curve::Line { start, end } => Some(Self::line(start, end)),
            Curve::Arc { center, start, end } => Some(Self::arc(start, end, turn(center, start, end))),
            Curve::Circle { .. } => None,
        }
    }

    pub fn reversed(self) -> Self {
        Self { start: self.end, end: self.start, bulge: -self.bulge }
    }

    pub fn turn(&self) -> f64 {
        4.0 * self.bulge.atan()
    }

    /// How far it gets away from the line between its ends.
    pub fn height(&self) -> f64 {
        self.bulge.abs() * distance(self.start, self.end) / 2.0
    }

    /// Of an arc.
    pub fn radius(&self) -> f64 {
        distance(self.start, self.end) * (1.0 / self.bulge + self.bulge).abs() / 4.0
    }

    /// Of an arc.
    pub fn halves(&self) -> [Self; 2] {
        let [x, y] = way(self.start, self.end);
        let aside = self.bulge / 2.0;
        let middle = [(self.start[0] + self.end[0]) / 2.0 + y * aside, (self.start[1] + self.end[1]) / 2.0 - x * aside];
        let bulge = self.bulge / (1.0 + self.bulge.hypot(1.0));
        [Self { start: self.start, end: middle, bulge }, Self { start: middle, end: self.end, bulge }]
    }

    /// Of an arc.
    pub fn center(&self) -> Point {
        let [x, y] = way(self.start, self.end);
        // How far it is to the left of the middle between the ends, as a share of their distance.
        let aside = (1.0 / self.bulge - self.bulge) / 4.0;
        [(self.start[0] + self.end[0]) / 2.0 - y * aside, (self.start[1] + self.end[1]) / 2.0 + x * aside]
    }
}

/// By how much an arc turns to the left, from 0 to a full turn.
fn turn(center: Point, start: Point, end: Point) -> f64 {
    (angle(way(center, end)) - angle(way(center, start))).rem_euclid(TAU)
}

pub(crate) fn way(from: Point, to: Point) -> Point {
    [to[0] - from[0], to[1] - from[1]]
}

pub(crate) fn distance(a: Point, b: Point) -> f64 {
    let [x, y] = way(a, b);
    x.hypot(y)
}

pub(crate) fn angle([x, y]: Point) -> f64 {
    y.atan2(x)
}
