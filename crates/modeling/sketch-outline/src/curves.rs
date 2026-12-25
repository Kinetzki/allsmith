use std::collections::HashMap;

use allsmith_doc_model::{EntityId, Point2, Sketch, SketchEntity, SketchGeometry};

use crate::{
    SketchError,
    points::{SAME_POINT, distance},
    segment::{Segment, SegmentKind},
};

/// A sketch curve in the direction its loop runs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Curve {
    pub entity: EntityId,
    pub segment: Segment,
}

impl Curve {
    pub fn reversed(&self) -> Self {
        Self { entity: self.entity, segment: self.segment.reversed() }
    }
}

type Points = HashMap<EntityId, Point2>;

/// Every curve that is not construction geometry, in sketch order.
pub fn of(sketch: &Sketch) -> Result<Vec<Curve>, SketchError> {
    let points = points(sketch);
    let curves = sketch.entities.iter().filter(|entity| !entity.construction);
    curves.filter_map(|entity| curve(entity, &points).transpose()).collect()
}

/// Checks that every curve has its points, so later features can rely on it.
pub fn check(sketch: &Sketch) -> Result<(), SketchError> {
    let points = points(sketch);
    sketch.entities.iter().try_for_each(|entity| match curve(entity, &points) {
        // Construction lines may be as degenerate as the user likes until something uses them.
        Err(SketchError::NoLength) if entity.construction => Ok(()),
        other => other.map(|_| ()),
    })
}

/// The ends of a line, which may be construction geometry.
pub fn line(sketch: &Sketch, id: EntityId) -> Option<(Point2, Point2)> {
    let points = points(sketch);
    let entity = sketch.entities.iter().find(|entity| entity.id == id)?;
    let SketchGeometry::Line { start, end } = entity.geometry else { return None };
    Some((*points.get(&start)?, *points.get(&end)?))
}

/// Points that belong to no curve and are not construction, in sketch order.
pub fn free_points(sketch: &Sketch) -> Vec<(EntityId, Point2)> {
    let is_used = |point: EntityId| {
        sketch.entities.iter().any(|entity| match entity.geometry {
            SketchGeometry::Point { .. } => false,
            SketchGeometry::Line { start, end } => [start, end].contains(&point),
            SketchGeometry::Arc { center, start, end } => [center, start, end].contains(&point),
            SketchGeometry::Circle { center, .. } => center == point,
        })
    };
    let points = sketch.entities.iter().filter(|entity| !entity.construction);
    points
        .filter_map(|entity| match entity.geometry {
            SketchGeometry::Point { at } if !is_used(entity.id) => Some((entity.id, at)),
            _ => None,
        })
        .collect()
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
            Segment::line(start, end)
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
            Segment::circle(center, radius)
        }
    };
    Ok(Some(Curve { entity: entity.id, segment }))
}
