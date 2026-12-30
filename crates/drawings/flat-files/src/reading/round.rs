//! Circles, arcs and ellipses.

use std::f64::consts::TAU;

use super::{NotRead, drawn::Drawn, placed::Placed};
use crate::{
    WITHIN,
    curve::{Piece, Point, angle, distance, way},
};

/// `center + axes[0] · cos t + axes[1] · sin t`, with `t` from `from` on by `turn`.
///
/// Whatever is done to the plane, it stays one of these. A circle that is scaled unevenly is an ellipse.
#[derive(Debug, Clone, Copy)]
pub struct Round {
    pub center: Point,
    pub axes: [Point; 2],
    /// In radians.
    pub from: f64,
    /// In radians, above 0 and at most a full turn.
    pub turn: f64,
}

impl Round {
    pub fn of_arc(piece: &Piece) -> Self {
        let center = piece.center();
        let radius = distance(center, piece.start);
        let handedness = piece.bulge.signum();
        Self {
            center,
            axes: [[radius, 0.0], [0.0, radius * handedness]],
            from: angle(way(center, piece.start)) * handedness,
            turn: piece.turn().abs(),
        }
    }

    pub fn placed(&self, by: &Placed) -> Self {
        Self { center: by.point(self.center), axes: self.axes.map(|axis| by.way(axis)), ..*self }
    }

    fn at(&self, t: f64) -> Point {
        let ([a, b], (sin, cos)) = (self.axes, t.sin_cos());
        [0, 1].map(|axis| self.center[axis] + a[axis] * cos + b[axis] * sin)
    }

    pub fn draw(&self, into: &mut Drawn) -> Result<(), NotRead> {
        /// In millimetres.
        const ROUNDING: f64 = 1e-3;
        const FULL: f64 = TAU - 1e-9;
        let [a, b] = self.axes;
        let (across, up) = (a[0].hypot(a[1]), b[0].hypot(b[1]));
        let radius = (across + up) / 2.0;
        let along = a[0] * b[0] + a[1] * b[1];
        if (across - up).abs() <= ROUNDING && along.abs() <= ROUNDING * radius {
            if self.turn >= FULL {
                return into.circle(self.center, radius);
            }
            let is_left = a[0] * b[1] - a[1] * b[0] > 0.0;
            let turn = if is_left { self.turn } else { -self.turn };
            return into.piece(Piece::arc(self.at(self.from), self.at(self.from + self.turn), turn));
        }
        // Between two points the curve is farther from the line the longer the step is.
        let step = 2.0 * (1.0 - WITHIN / across.max(up).max(WITHIN)).acos();
        let steps = (self.turn / step).ceil().max(1.0);
        let mut start = self.at(self.from);
        for index in 1..=steps as usize {
            let end = self.at(self.from + self.turn * index as f64 / steps);
            into.piece(Piece::line(start, end))?;
            start = end;
        }
        Ok(())
    }
}
