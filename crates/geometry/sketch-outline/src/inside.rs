//! Exact area and containment for loops of lines and arcs.
//!
//! Between an arc and the straight line that joins its ends lies a cap. A loop encloses what its straight lines do, with
//! the caps added or taken away.

use allsmith_doc_model::Point2;

use crate::{
    points::{cross, distance, moved, way},
    segment::{Segment, SegmentKind},
};

/// Positive for a counter-clockwise loop.
pub fn signed_area<'a>(segments: impl IntoIterator<Item = &'a Segment>) -> f64 {
    segments.into_iter().map(|segment| cross(segment.start, segment.end) / 2.0 + cap(segment)).sum()
}

fn cap(segment: &Segment) -> f64 {
    let turn = segment.turn();
    segment.radius * segment.radius * (turn - turn.sin()) / 2.0
}

/// The area that a loop encloses, times where the middle of that area is.
pub fn moment<'a>(segments: impl IntoIterator<Item = &'a Segment>) -> Point2 {
    segments.into_iter().fold([0.0; 2], |sum, segment| {
        let below_line = cross(segment.start, segment.end) / 6.0;
        let sum = moved(moved(sum, segment.start, below_line), segment.end, below_line);
        if segment.kind == SegmentKind::Line {
            return sum;
        }
        let from_center = 2.0 / 3.0 * segment.radius.powi(2) * (segment.turn() / 2.0).sin().powi(3);
        moved(moved(sum, segment.center, cap(segment)), way(segment.center, segment.middle()), from_center)
    })
}

/// Whether `point` lies inside a closed loop, which it must not lie on.
pub fn contains<'a>(segments: impl IntoIterator<Item = &'a Segment>, point: Point2) -> bool {
    segments.into_iter().fold(false, |is_inside, segment| is_inside ^ flips(segment, point))
}

/// Whether a segment changes the answer: either a ray from the point towards +X crosses its straight line, or the
/// point lies in its cap.
///
/// Both follow from the side of the straight line on which the point lies. So they agree also for a point on that line,
/// which may well be inside the loop.
fn flips(segment: &Segment, point: Point2) -> bool {
    let (start, end) = (segment.start, segment.end);
    let is_right = is_right_of(start, end, point);
    let is_crossed = (start[1] > point[1]) != (end[1] > point[1]) && is_right == (start[1] > end[1]);
    let is_in_circle = || distance(segment.center, point) < segment.radius;
    let is_in_cap = match segment.kind {
        SegmentKind::Line => false,
        SegmentKind::Circle => is_in_circle(),
        SegmentKind::Arc => is_right != segment.clockwise && is_in_circle(),
    };
    is_crossed ^ is_in_cap
}

/// Whether `point` lies to the right when one looks from `start` to `end`. A point on the line is taken for one beside
/// it towards +X or, where the line is level, towards +Y.
fn is_right_of(start: Point2, end: Point2, point: Point2) -> bool {
    let line = way(start, end);
    let side = cross(line, way(start, point));
    let is_right_of_line_through_it = if line[1] == 0.0 { line[0] < 0.0 } else { line[1] > 0.0 };
    side < 0.0 || (side == 0.0 && is_right_of_line_through_it)
}
