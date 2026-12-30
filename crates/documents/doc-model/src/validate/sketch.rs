//! Checks on sketch entities and constraints.

use super::{
    links::Scope,
    values::{Check, Within, coordinate, ensure, invalid, length, point, unique_ids},
};
use crate::{
    ConstraintRule, EntityId, ShapeKind, Sketch, SketchConstraint, SketchEntity, SketchGeometry,
    limits::{MAX_SKETCH_CONSTRAINTS, MAX_SKETCH_ENTITIES},
    lookup,
};

pub(crate) fn sketch(scope: Scope<'_>, sketch: &Sketch) -> Check {
    scope.plane("plane", &sketch.plane)?;
    size(sketch)?;
    unique_ids("entities", &sketch.entities)?;
    unique_ids("constraints", &sketch.constraints)?;
    for (index, item) in sketch.entities.iter().enumerate() {
        entity(scope, sketch, item).within_item("entities", index)?;
    }
    for (index, item) in sketch.constraints.iter().enumerate() {
        constraint(sketch, item).within_item("constraints", index)?;
    }
    Ok(())
}

/// Has to come before the checks that search the whole sketch for every item in it.
pub(crate) fn size(sketch: &Sketch) -> Check {
    let at_most = |field: &str, count: usize, most: usize, what: &str| {
        if count <= most {
            return Ok(());
        }
        let way_out = "divide it into several, or repeat a step with a pattern";
        Err(invalid(field, format!("a sketch can have at most {most} {what}; {way_out}")))
    };
    at_most("entities", sketch.entities.len(), MAX_SKETCH_ENTITIES, "points and curves")?;
    at_most("constraints", sketch.constraints.len(), MAX_SKETCH_CONSTRAINTS, "constraints")
}

pub(crate) fn entity(scope: Scope<'_>, sketch: &Sketch, entity: &SketchEntity) -> Check {
    geometry(sketch, &entity.geometry).within("geometry")?;
    let Some(edge) = &entity.follows else { return Ok(()) };
    let is_curve = !matches!(entity.geometry, SketchGeometry::Point { .. });
    ensure(is_curve, "follows", "is only for lines, arcs and circles")?;
    scope.shape("follows", edge, ShapeKind::Edge)
}

fn geometry(sketch: &Sketch, geometry: &SketchGeometry) -> Check {
    let distinct_points = |points: &[(&str, EntityId)]| {
        for (index, (field, id)) in points.iter().enumerate() {
            is_point(sketch, field, *id)?;
            let repeated = points[..index].iter().any(|(_, earlier)| earlier == id);
            ensure(!repeated, field, "must be a different point than the others")?;
        }
        Ok(())
    };
    match geometry {
        SketchGeometry::Point { at } => point("at", at),
        SketchGeometry::Line { start, end } => distinct_points(&[("start", *start), ("end", *end)]),
        SketchGeometry::Arc { center, start, end } => {
            distinct_points(&[("center", *center), ("start", *start), ("end", *end)])
        }
        SketchGeometry::Circle { center, radius } => {
            is_point(sketch, "center", *center)?;
            length("radius", *radius)
        }
    }
}

pub(crate) fn constraint(sketch: &Sketch, constraint: &SketchConstraint) -> Check {
    rule(sketch, &constraint.rule).within("rule")
}

fn rule(sketch: &Sketch, rule: &ConstraintRule) -> Check {
    let is_point = |field: &str, id: &EntityId| is_point(sketch, field, *id);
    let is_line = |field: &str, id: &EntityId| ensure(shape_of(sketch, *id)? == Shape::Line, field, "must be a line");
    match rule {
        ConstraintRule::Coincident { a, b } => {
            is_point("a", a)?;
            is_point("b", b)?;
            differ(a, b)
        }
        ConstraintRule::PointOn { point, curve } => {
            is_point("point", point)?;
            let shape = shape_of(sketch, *curve)?;
            ensure(shape != Shape::Point, "curve", "must be a line, arc or circle")
        }
        ConstraintRule::Horizontal { line } | ConstraintRule::Vertical { line } => is_line("line", line),
        ConstraintRule::Parallel { a, b } | ConstraintRule::Perpendicular { a, b } => {
            is_line("a", a)?;
            is_line("b", b)?;
            differ(a, b)
        }
        ConstraintRule::Tangent { a, b } => {
            let shapes = (shape_of(sketch, *a)?, shape_of(sketch, *b)?);
            let fits = matches!(shapes, (Shape::Round, Shape::Line | Shape::Round) | (Shape::Line, Shape::Round));
            ensure(fits, "b", "must make a pair of a line and an arc or circle, or of two arcs or circles")?;
            differ(a, b)
        }
        ConstraintRule::Equal { a, b } => {
            let shapes = (shape_of(sketch, *a)?, shape_of(sketch, *b)?);
            let fits = matches!(shapes, (Shape::Line, Shape::Line) | (Shape::Round, Shape::Round));
            ensure(fits, "b", "must make a pair of two lines, or of two arcs or circles")?;
            differ(a, b)
        }
        ConstraintRule::Distance { a, b, value } => {
            let shapes = (shape_of(sketch, *a)?, shape_of(sketch, *b)?);
            let fits = matches!(shapes, (Shape::Point, Shape::Point | Shape::Line) | (Shape::Line, Shape::Point));
            ensure(fits, "b", "must make a pair of two points, or of a point and a line")?;
            differ(a, b)?;
            length("value", *value)
        }
        ConstraintRule::HorizontalDistance { a, b, value } | ConstraintRule::VerticalDistance { a, b, value } => {
            is_point("a", a)?;
            is_point("b", b)?;
            differ(a, b)?;
            coordinate("value", *value)
        }
        ConstraintRule::Radius { curve, value } | ConstraintRule::Diameter { curve, value } => {
            ensure(shape_of(sketch, *curve)? == Shape::Round, "curve", "must be an arc or circle")?;
            length("value", *value)
        }
        ConstraintRule::Angle { a, b, degrees } => {
            is_line("a", a)?;
            is_line("b", b)?;
            differ(a, b)?;
            ensure(degrees.abs() <= 360.0, "degrees", "must be between -360 and 360")
        }
        ConstraintRule::Midpoint { point, line } => {
            is_point("point", point)?;
            is_line("line", line)
        }
        ConstraintRule::Symmetric { a, b, line } => {
            is_point("a", a)?;
            is_point("b", b)?;
            is_line("line", line)?;
            differ(a, b)
        }
        ConstraintRule::Fixed { point: id, at } => {
            is_point("point", id)?;
            point("at", at)
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    Point,
    Line,
    Round,
}

fn shape_of(sketch: &Sketch, id: EntityId) -> Result<Shape, crate::DocError> {
    Ok(match lookup::find(&sketch.entities, id)?.geometry {
        SketchGeometry::Point { .. } => Shape::Point,
        SketchGeometry::Line { .. } => Shape::Line,
        SketchGeometry::Arc { .. } | SketchGeometry::Circle { .. } => Shape::Round,
    })
}

fn is_point(sketch: &Sketch, field: &str, id: EntityId) -> Check {
    ensure(shape_of(sketch, id)? == Shape::Point, field, "must be a point")
}

fn differ(a: &EntityId, b: &EntityId) -> Check {
    ensure(a != b, "b", "must be different from a")
}
