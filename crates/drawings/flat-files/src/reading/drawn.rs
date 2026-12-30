//! Everything that is drawn, in millimetres, with ends that are not joined yet.

use super::NotRead;
use crate::{
    WITHIN,
    curve::{Piece, Point},
};

#[derive(Debug, Clone, Copy)]
pub enum Stroke {
    Piece(Piece),
    Circle { center: Point, radius: f64 },
}

#[derive(Default)]
pub struct Drawn {
    pub strokes: Vec<Stroke>,
}

impl Drawn {
    /// Files with more are not for sketches, so nobody has to wait until all of them are counted.
    pub const MOST: usize = 50_000;

    pub fn piece(&mut self, piece: Piece) -> Result<(), NotRead> {
        /// In millimetres. The centre of an arc that is nearly straight lies beyond everything that a sketch can hold.
        const LARGEST_RADIUS: f64 = 1e5;
        if piece.bulge != 0.0 && piece.radius() > LARGEST_RADIUS {
            if piece.height() <= WITHIN {
                return self.piece(Piece::line(piece.start, piece.end));
            }
            return piece.halves().into_iter().try_for_each(|half| self.piece(half));
        }
        let ends = [piece.start, piece.end].into_iter().flatten();
        self.push(Stroke::Piece(piece), ends.chain([piece.height()]))
    }

    pub fn circle(&mut self, center: Point, radius: f64) -> Result<(), NotRead> {
        self.push(Stroke::Circle { center, radius }, center.into_iter().chain([radius]))
    }

    fn push(&mut self, stroke: Stroke, numbers: impl IntoIterator<Item = f64>) -> Result<(), NotRead> {
        /// Beyond this, ends that are 0.02 mm apart could no longer be told from each other.
        const FARTHEST: f64 = 1e11;
        if !numbers.into_iter().all(|number| number.abs() <= FARTHEST) {
            return Err(NotRead::not_dxf("something is drawn too far away or too large"));
        }
        if self.strokes.len() == Self::MOST {
            return Err(NotRead::TooManyCurves { count: Self::MOST + 1 });
        }
        self.strokes.push(stroke);
        Ok(())
    }
}
