use std::f64::consts::TAU;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Length, Patch, Point};

/// How far straight pieces may stray from the curve they stand for, in nanometres (A126).
pub const MAX_DEVIATION: f64 = 5_000.0;

const MIN_CIRCLE_PIECES: u32 = 8;

/// Something drawn on a page, a footprint or a board.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum Shape {
    /// Joined lines with two open ends.
    Lines {
        points: Vec<Point>,
    },
    /// The last point joins the first.
    Polygon {
        points: Vec<Point>,
    },
    /// From one corner to the opposite one.
    Rectangle {
        from: Point,
        to: Point,
    },
    Circle {
        center: Point,
        radius: Length,
    },
    /// From `start` over `middle` to `end`.
    Arc {
        start: Point,
        middle: Point,
        end: Point,
    },
    /// Starts at the first point, ends at the last, and is drawn towards the two between them.
    Curve {
        points: [Point; 4],
    },
}

impl Shape {
    pub fn is_closed(&self) -> bool {
        matches!(self, Self::Polygon { .. } | Self::Rectangle { .. } | Self::Circle { .. })
    }

    /// The shape in straight pieces. A closed one does not repeat its first point.
    pub fn path(&self) -> Vec<Point> {
        self.path_within(MAX_DEVIATION)
    }

    /// The same with pieces that stray from curves by at most this many nanometres.
    pub fn path_within(&self, deviation: f64) -> Vec<Point> {
        match self {
            Self::Lines { points } | Self::Polygon { points } => points.clone(),
            Self::Rectangle { from, to } => vec![*from, Point::nm(to.x, from.y), *to, Point::nm(from.x, to.y)],
            Self::Circle { center, radius } => circle(*center, radius.nm() as f64, deviation),
            Self::Arc { start, middle, end } => arc(*start, *middle, *end, deviation),
            Self::Curve { points } => curve(points, deviation),
        }
    }

    /// What a pen of this width leaves, together with the inside when it is filled.
    pub fn patches(&self, width: Length, filled: bool) -> Vec<Patch> {
        let radius = width.nm() / 2;
        if let (Self::Circle { center, radius: circle }, true) = (self, filled) {
            return vec![Patch::disc(*center, circle.nm() + radius)];
        }
        let path = self.path();
        if filled && self.is_closed() {
            return vec![Patch { core: path, radius }];
        }
        let mut patches = Vec::new();
        if width > Length::ZERO {
            let last = self.is_closed().then(|| Some((*path.last()?, *path.first()?))).flatten();
            let pieces = path.windows(2).map(|piece| (piece[0], piece[1])).chain(last);
            patches.extend(pieces.map(|(from, to)| Patch::line(from, to, width.nm())));
        }
        if filled && path.len() > 2 {
            patches.push(Patch::polygon(path));
        }
        patches
    }
}

/// The largest turn that keeps a chord this near to its arc.
fn largest_turn(radius: f64, deviation: f64) -> f64 {
    if radius <= deviation { TAU / f64::from(MIN_CIRCLE_PIECES) } else { 2.0 * (1.0 - deviation / radius).acos() }
}

fn on_circle([x, y]: [f64; 2], radius: f64, angle: f64) -> Point {
    let (sin, cos) = angle.sin_cos();
    Point::nm((x + radius * cos).round() as i64, (y + radius * sin).round() as i64)
}

fn circle(center: Point, radius: f64, deviation: f64) -> Vec<Point> {
    let pieces = (TAU / largest_turn(radius, deviation)).ceil() as u32;
    // In quarters that are alike, so that it is as wide and as high as the circle.
    let pieces = pieces.max(MIN_CIRCLE_PIECES).next_multiple_of(4);
    let center = [center.x as f64, center.y as f64];
    (0..pieces).map(|index| on_circle(center, radius, TAU * f64::from(index) / f64::from(pieces))).collect()
}

fn arc(start: Point, middle: Point, end: Point, deviation: f64) -> Vec<Point> {
    let Some([x, y]) = center_of(start, middle, end) else {
        return vec![start, middle, end];
    };
    let angle_of = |point: Point| (point.y as f64 - y).atan2(point.x as f64 - x);
    let first = angle_of(start);
    let to_middle = (angle_of(middle) - first).rem_euclid(TAU);
    let to_end = (angle_of(end) - first).rem_euclid(TAU);
    let sweep = if to_middle <= to_end { to_end } else { to_end - TAU };
    let radius = (start.x as f64 - x).hypot(start.y as f64 - y);
    let pieces = (sweep.abs() / largest_turn(radius, deviation)).ceil().max(1.0) as u32;
    let between =
        (1..pieces).map(|index| on_circle([x, y], radius, first + sweep * f64::from(index) / f64::from(pieces)));
    std::iter::once(start).chain(between).chain([end]).collect()
}

/// None when the points lie on one line.
fn center_of(a: Point, b: Point, c: Point) -> Option<[f64; 2]> {
    let relative = |point: Point| [(point.x - a.x) as f64, (point.y - a.y) as f64];
    let ([bx, by], [cx, cy]) = (relative(b), relative(c));
    let cross = 2.0 * (bx * cy - by * cx);
    let (b_square, c_square) = (bx * bx + by * by, cx * cx + cy * cy);
    // The arc is flatter than a nanometre over its whole length.
    if cross.abs() <= 2.0 * c_square.max(b_square).sqrt() {
        return None;
    }
    let x = (cy * b_square - by * c_square) / cross;
    let y = (bx * c_square - cx * b_square) / cross;
    Some([a.x as f64 + x, a.y as f64 + y])
}

fn curve(points: &[Point; 4], deviation: f64) -> Vec<Point> {
    let [a, b, c, d] = points.map(|point| [point.x as f64, point.y as f64]);
    let bend = |p: [f64; 2], q: [f64; 2], r: [f64; 2]| (p[0] - 2.0 * q[0] + r[0]).hypot(p[1] - 2.0 * q[1] + r[1]);
    let pieces = (0.75 * bend(a, b, c).max(bend(b, c, d)) / deviation).sqrt().ceil().max(1.0) as u32;
    let at = |t: f64| {
        let s = 1.0 - t;
        let weights = [s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t];
        let along = |axis: usize| {
            (weights[0] * a[axis] + weights[1] * b[axis] + weights[2] * c[axis] + weights[3] * d[axis]).round() as i64
        };
        Point::nm(along(0), along(1))
    };
    (0..=pieces).map(|index| at(f64::from(index) / f64::from(pieces))).collect()
}
