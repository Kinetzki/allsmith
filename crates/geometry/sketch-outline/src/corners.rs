//! Straight pieces in the place of curves.

use std::f64::consts::FRAC_PI_4;

use allsmith_doc_model::Point2;
use allsmith_electronics_model::turn_inside;

use crate::{
    Loop,
    segment::{Segment, SegmentKind},
};

/// In millimetres. A little below the promised 5 µm, because corners of boards are rounded to whole nanometres.
const MAX_DEVIATION: f64 = 0.004_99;

impl Loop {
    /// Corners in millimetres, at most 5 µm away from the curves. The first is not repeated.
    pub fn corners(&self) -> Vec<Point2> {
        self.segments().flat_map(Segment::corners).collect()
    }
}

impl Segment {
    /// Its start and as many further points as keep straight pieces at most 5 µm away from it, without its end.
    pub fn corners(&self) -> impl Iterator<Item = Point2> + use<> {
        let (curve, first, turn) = (*self, self.start_angle(), self.turn());
        let pieces = match self.kind {
            SegmentKind::Line => 1,
            // An even number, so that the middle of a circle stays where it is, and an arc keeps a corner between its
            // ends and encloses something even with a single line.
            _ => ((turn.abs() / largest_turn(self.radius)).ceil() as u32).max(1).next_multiple_of(2),
        };
        let between = (1..pieces).map(move |piece| curve.point_at(first + turn * f64::from(piece) / f64::from(pieces)));
        std::iter::once(self.start).chain(between)
    }
}

/// How far an arc may turn before it strays too far from the straight line between its ends.
fn largest_turn(radius: f64) -> f64 {
    turn_inside(radius, MAX_DEVIATION).min(FRAC_PI_4)
}
