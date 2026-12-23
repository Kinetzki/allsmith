use std::{collections::HashMap, f64::consts::TAU};

use allsmith_doc_model::{EntityId, Point2, Sketch, SketchEntity, SketchGeometry};
use allsmith_occt_bridge::{Segment, SegmentKind};

use super::{SAME_POINT, SketchError, distance};

/// A sketch curve in the direction it is currently walked.
#[derive(Debug, Clone, PartialEq)]
pub struct Curve {
    pub entity: EntityId,
    pub segment: Segment,
}

impl Curve {
    pub fn reversed(&self) -> Self {
        let Segment { start, end, clockwise, .. } = self.segment;
        let segment = Segment { start: end, end: start, clockwise: !clockwise, ..self.segment };
        Self { entity: self.entity, segment }
    }
}

/// The unit vector along which a curve leaves its start.
pub fn direction(segment: &Segment) -> Point2 {
    let Segment { start, end, center, .. } = *segment;
    let [x, y] = match segment.kind {
        SegmentKind::Line => [end[0] - start[0], end[1] - start[1]],
        _ if segment.clockwise => [start[1] - center[1], center[0] - start[0]],
        _ => [center[1] - start[1], start[0] - center[0]],
    };
    let length = x.hypot(y);
    [x / length, y / length]
}

/// The point of an arc or circle in the direction `angle` from its centre.
pub fn point_at(segment: &Segment, angle: f64) -> Point2 {
    let Segment { center: [x, y], radius, .. } = *segment;
    [x + radius * angle.cos(), y + radius * angle.sin()]
}

/// Whether an arc or circle runs through the direction `angle` from its centre.
pub fn passes(segment: &Segment, angle: f64) -> bool {
    let [x, y] = segment.center;
    let angle_of = |at: Point2| (at[1] - y).atan2(at[0] - x);
    let turn = |from: f64, to: f64| (to - from).rem_euclid(TAU);
    let (from, to) = if segment.clockwise { (segment.end, segment.start) } else { (segment.start, segment.end) };
    segment.kind == SegmentKind::Circle || turn(angle_of(from), angle) <= turn(angle_of(from), angle_of(to))
}

/// The lowest and highest value that `value` has on the curves. It must be linear.
pub fn range<'a>(segments: impl IntoIterator<Item = &'a Segment>, value: impl Fn(Point2) -> f64) -> (f64, f64) {
    let [x, y] = [[1.0, 0.0], [0.0, 1.0]].map(|axis| value(axis) - value([0.0; 2]));
    let uphill = y.atan2(x);
    let mut values = Vec::new();
    for segment in segments {
        values.extend([value(segment.start), value(segment.end)]);
        if segment.kind != SegmentKind::Line {
            let turning = [uphill, uphill + TAU / 2.0].into_iter().filter(|angle| passes(segment, *angle));
            values.extend(turning.map(|angle| value(point_at(segment, angle))));
        }
    }
    values.into_iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), at| (low.min(at), high.max(at)))
}

type Points = HashMap<EntityId, Point2>;

/// Every curve that is not construction geometry, in sketch order.
pub fn of(sketch: &Sketch) -> Result<Vec<Curve>, SketchError> {
    let points = points(sketch);
    let curves = sketch.entities.iter().filter(|entity| !entity.construction);
    curves.filter_map(|entity| curve(entity, &points).transpose()).collect()
}

pub fn check(sketch: &Sketch) -> Result<(), SketchError> {
    let points = points(sketch);
    sketch.entities.iter().try_for_each(|entity| match curve(entity, &points) {
        // Construction lines may be as degenerate as the user likes until something uses them.
        Err(SketchError::NoLength) if entity.construction => Ok(()),
        other => other.map(|_| ()),
    })
}

pub fn line(sketch: &Sketch, id: EntityId) -> Option<(Point2, Point2)> {
    let points = points(sketch);
    let entity = sketch.entities.iter().find(|entity| entity.id == id)?;
    let SketchGeometry::Line { start, end } = entity.geometry else { return None };
    Some((*points.get(&start)?, *points.get(&end)?))
}

fn points(sketch: &Sketch) -> Points {
    let at = |entity: &SketchEntity| match entity.geometry {
        SketchGeometry::Point { at } => Some((entity.id, at)),
        _ => None,
    };
    sketch.entities.iter().filter_map(at).collect()
}

fn curve(entity: &SketchEntity, points: &Points) -> Result<Option<Curve>, SketchError> {
    let find = |id: EntityId| points.get(&id).copied().ok_or(SketchError::MissingPoint);
    let segment = match entity.geometry {
        SketchGeometry::Point { .. } => return Ok(None),
        SketchGeometry::Line { start, end } => {
            let (start, end) = (find(start)?, find(end)?);
            if distance(start, end) < SAME_POINT {
                return Err(SketchError::NoLength);
            }
            Segment { kind: SegmentKind::Line, start, end, center: [0.0; 2], radius: 0.0, clockwise: false }
        }
        SketchGeometry::Arc { center, start, end } => {
            let (center, start, end) = (find(center)?, find(start)?, find(end)?);
            let (first, last) = (distance(center, start), distance(center, end));
            if distance(start, end) < SAME_POINT || first < SAME_POINT {
                return Err(SketchError::NoLength);
            }
            if (first - last).abs() > SAME_POINT {
                return Err(SketchError::UnevenArc);
            }
            Segment { kind: SegmentKind::Arc, start, end, center, radius: (first + last) / 2.0, clockwise: false }
        }
        SketchGeometry::Circle { center, radius } => {
            let center = find(center)?;
            if radius < SAME_POINT || !radius.is_finite() {
                return Err(SketchError::NoLength);
            }
            let start = [center[0] + radius, center[1]];
            Segment { kind: SegmentKind::Circle, start, end: start, center, radius, clockwise: false }
        }
    };
    Ok(Some(Curve { entity: entity.id, segment }))
}
