use std::f64::consts::{PI, TAU};

use allsmith_doc_model::Point2;

use crate::{
    bounds::Bounds,
    points::{SAME_POINT, cross, distance, dot, length, moved, way},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SegmentKind {
    Line,
    Arc,
    Circle,
}

/// A curve from `start` to `end`. Lines leave the circle's fields at 0, and a circle ends where it starts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Segment {
    pub kind: SegmentKind,
    pub start: Point2,
    pub end: Point2,
    pub center: Point2,
    pub radius: f64,
    pub clockwise: bool,
}

impl Segment {
    pub fn line(start: Point2, end: Point2) -> Self {
        Self { kind: SegmentKind::Line, start, end, center: [0.0; 2], radius: 0.0, clockwise: false }
    }

    /// Counter-clockwise.
    pub fn circle(center: Point2, radius: f64) -> Self {
        let start = [center[0] + radius, center[1]];
        Self { kind: SegmentKind::Circle, start, end: start, center, radius, clockwise: false }
    }

    /// The arc from `start` over `middle` to `end`. A line, if the three lie on one.
    pub fn through(start: Point2, middle: Point2, end: Point2) -> Self {
        let (to_middle, to_end) = (way(start, middle), way(start, end));
        let turn = cross(to_middle, to_end);
        let (near, far) = (dot(to_middle, to_middle), dot(to_end, to_end));
        let to_center = [
            (to_end[1] * near - to_middle[1] * far) / (2.0 * turn),
            (to_middle[0] * far - to_end[0] * near) / (2.0 * turn),
        ];
        let radius = length(to_center);
        // All of it lies as good as on the line then.
        if !radius.is_finite() || far / (8.0 * radius) < SAME_POINT && near < far {
            return Self::line(start, end);
        }
        Self { kind: SegmentKind::Arc, start, end, center: moved(start, to_center, 1.0), radius, clockwise: turn < 0.0 }
    }

    pub fn length(&self) -> f64 {
        match self.kind {
            SegmentKind::Line => distance(self.start, self.end),
            _ => self.turn().abs() * self.radius,
        }
    }

    /// The unit vector along which the curve leaves its start.
    pub fn direction(&self) -> Point2 {
        let [x, y] = way(self.center, self.start);
        let [x, y] = match self.kind {
            SegmentKind::Line => way(self.start, self.end),
            _ if self.clockwise => [y, -x],
            _ => [-y, x],
        };
        let length = length([x, y]);
        [x / length, y / length]
    }

    pub(crate) fn reversed(&self) -> Self {
        Self { start: self.end, end: self.start, clockwise: !self.clockwise, ..*self }
    }

    /// The point of an arc's circle in the direction `angle` from its centre.
    pub(crate) fn point_at(&self, angle: f64) -> Point2 {
        moved(self.center, [angle.cos(), angle.sin()], self.radius)
    }

    pub(crate) fn start_angle(&self) -> f64 {
        angle(way(self.center, self.start))
    }

    /// How far an arc turns in radians, positive when counter-clockwise. 0 for lines.
    pub(crate) fn turn(&self) -> f64 {
        let turn = match self.kind {
            SegmentKind::Line => return 0.0,
            SegmentKind::Circle => TAU,
            SegmentKind::Arc => {
                let turn = angle(way(self.center, self.end)) - self.start_angle();
                if self.clockwise { (-turn).rem_euclid(TAU) } else { turn.rem_euclid(TAU) }
            }
        };
        if self.clockwise { -turn } else { turn }
    }

    /// Whether an arc runs through the direction `to` from its centre.
    pub(crate) fn passes(&self, to: Point2) -> bool {
        let (from, until) = if self.clockwise { (self.end, self.start) } else { (self.start, self.end) };
        let (from, until) = (way(self.center, from), way(self.center, until));
        let (is_after_start, is_before_end) = (cross(from, to) >= 0.0, cross(to, until) >= 0.0);
        self.kind == SegmentKind::Circle
            || if cross(from, until) >= 0.0 { is_after_start && is_before_end } else { is_after_start || is_before_end }
    }

    /// The point halfway along the curve.
    pub fn middle(&self) -> Point2 {
        match self.kind {
            SegmentKind::Line => moved(self.start, way(self.start, self.end), 0.5),
            _ => self.point_at(self.start_angle() + self.turn() / 2.0),
        }
    }

    /// The point of the curve closest to `place`.
    pub(crate) fn nearest(&self, place: Point2) -> Point2 {
        if self.kind == SegmentKind::Line {
            let along = way(self.start, self.end);
            let share = dot(way(self.start, place), along) / dot(along, along);
            return moved(self.start, along, share.clamp(0.0, 1.0));
        }
        let outward = way(self.center, place);
        let distance_to_center = length(outward);
        if distance_to_center > 0.0 && self.passes(outward) {
            return moved(self.center, outward, self.radius / distance_to_center);
        }
        if distance(self.start, place) <= distance(self.end, place) { self.start } else { self.end }
    }

    pub(crate) fn bounds(&self) -> Bounds {
        let ends = Bounds::around(self.start, self.end);
        if self.kind == SegmentKind::Line {
            return ends;
        }
        let outermost = [[1.0, 0.0], [0.0, 1.0], [-1.0, 0.0], [0.0, -1.0]].into_iter().filter(|to| self.passes(*to));
        let points = outermost.map(|to| moved(self.center, to, self.radius));
        points.fold(ends, |bounds, point| bounds.and(Bounds::around(point, point)))
    }
}

fn angle([x, y]: Point2) -> f64 {
    y.atan2(x)
}

/// The lowest and highest value that `value` has on the curves. It must be linear.
pub fn range<'a>(segments: impl IntoIterator<Item = &'a Segment>, value: impl Fn(Point2) -> f64) -> (f64, f64) {
    let uphill = angle([[1.0, 0.0], [0.0, 1.0]].map(|axis| value(axis) - value([0.0; 2])));
    let mut values = Vec::new();
    for segment in segments {
        values.extend([value(segment.start), value(segment.end)]);
        if segment.kind != SegmentKind::Line {
            let turning = [uphill, uphill + PI].into_iter().filter(|angle| segment.passes([angle.cos(), angle.sin()]));
            values.extend(turning.map(|angle| value(segment.point_at(angle))));
        }
    }
    values.into_iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), at| (low.min(at), high.max(at)))
}
