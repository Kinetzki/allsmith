use super::{Angle, Point, Turn};
use crate::Side;

/// Moves what is drawn around an origin to where it stands on a page or board.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    at: Point,
    /// Where the unit vectors along x and y point.
    x: [f64; 2],
    y: [f64; 2],
}

impl Frame {
    pub const HERE: Self = Self { at: Point::ORIGIN, x: [1.0, 0.0], y: [0.0, 1.0] };

    pub fn new(at: Point, angle: Angle) -> Self {
        let [cos, sin] = angle.direction();
        Self { at, x: [cos, sin], y: [-sin, cos] }
    }

    /// As KiCad flips footprints: on the back, y is mirrored before the turn.
    pub fn on_board(at: Point, angle: Angle, side: Side) -> Self {
        let front = Self::new(at, angle);
        match side {
            Side::Front => front,
            Side::Back => Self { y: front.y.map(|value| -value), ..front },
        }
    }

    /// As KiCad places symbols: turned first, then mirrored left to right.
    pub fn on_page(at: Point, turn: Turn, mirrored: bool) -> Self {
        let turned = Self::new(at, turn.into());
        if !mirrored {
            return turned;
        }
        let mirror = |[x, y]: [f64; 2]| [-x, y];
        Self { at, x: mirror(turned.x), y: mirror(turned.y) }
    }

    /// The frame of something that stands at `inner` within this one.
    pub fn then(&self, inner: &Self) -> Self {
        Self { at: self.point(inner.at), x: self.vector(inner.x), y: self.vector(inner.y) }
    }

    pub fn point(&self, point: Point) -> Point {
        let [x, y] = self.vector([point.x as f64, point.y as f64]);
        self.at + Point::nm(x.round() as i64, y.round() as i64)
    }

    /// The way back: a point of the page or board as seen from here.
    pub fn own_point(&self, point: Point) -> Point {
        let Point { x, y } = point - self.at;
        let along = |[to_x, to_y]: [f64; 2]| (x as f64 * to_x + y as f64 * to_y).round() as i64;
        Point::nm(along(self.x), along(self.y))
    }

    pub fn vector(&self, [x, y]: [f64; 2]) -> [f64; 2] {
        [self.x[0] * x + self.y[0] * y, self.x[1] * x + self.y[1] * y]
    }

    pub fn origin(&self) -> Point {
        self.at
    }

    pub fn is_mirrored(&self) -> bool {
        self.x[0] * self.y[1] - self.x[1] * self.y[0] < 0.0
    }
}
