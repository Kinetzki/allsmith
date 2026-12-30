//! Checks on part features.

use std::collections::BTreeSet;

use super::{
    links::Scope,
    sketch,
    values::{Check, Within, coordinate, ensure, invalid, length, optional_name, text, turn},
};
use crate::{
    BodyId, BodyMotion, BodyOperation, ExtrudeDirection, ExtrudeEnd, Feature, FeatureId, FeatureKind, HoleDepth,
    HoleStyle, ShapeKind, ShapeRef,
    limits::{MAX_BODY_COPIES, MAX_LENGTH_MM, MAX_PATTERN_COUNT, MAX_REPEATED_STEPS, MAX_SCALE, MIN_SCALE},
};

pub(crate) fn feature(scope: Scope<'_>, feature: &Feature) -> Check {
    optional_name("name", &feature.name)?;
    kind(scope, &feature.kind).within("kind")
}

pub(crate) fn kind(scope: Scope<'_>, kind: &FeatureKind) -> Check {
    match kind {
        FeatureKind::Sketch { sketch } => sketch::sketch(scope, sketch).within("sketch"),
        FeatureKind::Extrude { sketch, distance, direction, until, other_side, operation } => {
            scope.sketch("sketch", *sketch)?;
            match until {
                None => length("distance", *distance)?,
                Some(end) => {
                    let is_usable = (0.0..=MAX_LENGTH_MM).contains(distance);
                    ensure(
                        is_usable,
                        "distance",
                        &format!("must be a number from 0 to {MAX_LENGTH_MM}, or be left out"),
                    )?;
                    extrude_end(scope, end, *direction, operation)?;
                }
            }
            if let Some(distance) = other_side {
                ensure(until.is_none(), "other_side", "a second side only goes with a distance on the first one")?;
                let is_one_way = *direction != ExtrudeDirection::Symmetric;
                ensure(is_one_way, "other_side", "both sides go equally far already, so choose one direction first")?;
                length("other_side", *distance)?;
            }
            scope.operation(operation)
        }
        FeatureKind::Revolve { sketch, axis, angle, operation } => {
            scope.sketch("sketch", *sketch)?;
            scope.axis("axis", axis)?;
            turn("angle", *angle)?;
            scope.operation(operation)
        }
        FeatureKind::Sweep { profile, path, operation } => {
            scope.sketch("profile", *profile)?;
            scope.sketch("path", *path)?;
            ensure(profile != path, "path", "must be a different sketch than the profile")?;
            scope.operation(operation)
        }
        FeatureKind::Loft { profiles, ruled: _, operation } => {
            ensure(profiles.len() >= 2, "profiles", "must name at least two sketches")?;
            distinct("profiles", profiles)?;
            profiles.iter().enumerate().try_for_each(|(index, id)| scope.sketch(&format!("profiles[{index}]"), *id))?;
            scope.operation(operation)
        }
        FeatureKind::Fillet { edges, radius } => {
            shapes(scope, "edges", edges, ShapeKind::Edge)?;
            length("radius", *radius)
        }
        FeatureKind::Chamfer { edges, distance, second } => {
            shapes(scope, "edges", edges, ShapeKind::Edge)?;
            length("distance", *distance)?;
            let Some(second) = second else { return Ok(()) };
            length("second.distance", second.distance)?;
            scope.shape("second.on", &second.on, ShapeKind::Face)
        }
        FeatureKind::Shell { openings, thickness, outward: _ } => {
            shapes(scope, "openings", openings, ShapeKind::Face)?;
            length("thickness", *thickness)
        }
        FeatureKind::Hole { sketch, diameter, depth, style, thread, target } => {
            scope.sketch("sketch", *sketch)?;
            length("diameter", *diameter)?;
            hole_shape(*diameter, depth, style)?;
            if let Some(thread) = thread {
                ensure(!thread.trim().is_empty(), "thread", "must not be empty")?;
                text("thread", thread)?;
            }
            target.map_or(Ok(()), |target| scope.body("target", target))
        }
        FeatureKind::LinearPattern { source, axis, spacing, count, second } => {
            repeated(scope, source)?;
            scope.axis("axis", axis)?;
            length("spacing", *spacing)?;
            pattern_count("count", *count)?;
            let Some(second) = second else { return Ok(()) };
            scope.axis("second.axis", &second.axis)?;
            length("second.spacing", second.spacing)?;
            pattern_count("second.count", second.count)?;
            let is_few = count * second.count <= MAX_PATTERN_COUNT;
            let reason = format!("both directions together must make at most {MAX_PATTERN_COUNT} places");
            ensure(is_few, "second.count", &reason)
        }
        FeatureKind::CircularPattern { source, axis, angle, count } => {
            repeated(scope, source)?;
            scope.axis("axis", axis)?;
            turn("angle", *angle)?;
            pattern_count("count", *count)
        }
        FeatureKind::Mirror { source, plane } => {
            repeated(scope, source)?;
            scope.plane("plane", plane)
        }
        FeatureKind::MoveBodies { bodies: moved, motion, copies } => {
            bodies(scope, "bodies", moved)?;
            body_motion(scope, motion).within("motion")?;
            ensure(*copies <= MAX_BODY_COPIES, "copies", &format!("must be at most {MAX_BODY_COPIES}"))?;
            let goes_on = matches!(motion, BodyMotion::Move { .. } | BodyMotion::Turn { .. });
            ensure(goes_on || *copies <= 1, "copies", "only a move or a turn can make more than one copy")
        }
        FeatureKind::SplitBody { body, plane, keep: _ } => {
            scope.body("body", *body)?;
            scope.plane("plane", plane)
        }
        FeatureKind::Boolean { target, tools, operation: _ } => {
            scope.body("target", *target)?;
            ensure(!tools.contains(target), "tools", "must not contain the target")?;
            bodies(scope, "tools", tools)
        }
        FeatureKind::Imported { file, source_name } => {
            file_name("file", file)?;
            text("source_name", source_name)
        }
    }
}

fn extrude_end(scope: Scope<'_>, end: &ExtrudeEnd, direction: ExtrudeDirection, operation: &BodyOperation) -> Check {
    match end {
        ExtrudeEnd::ThroughAll => {
            let meets_a_body = matches!(operation, BodyOperation::Cut { .. } | BodyOperation::Intersect { .. });
            ensure(meets_a_body, "until", "going through all needs a body to cut or to share space with")
        }
        ExtrudeEnd::Face { face, offset } => {
            let is_one_way = direction != ExtrudeDirection::Symmetric;
            ensure(is_one_way, "direction", "a face can only be reached in one direction, not on both sides")?;
            scope.shape("until.face", face, ShapeKind::Face)?;
            coordinate("until.offset", *offset)
        }
    }
}

fn hole_shape(diameter: f64, depth: &HoleDepth, style: &HoleStyle) -> Check {
    let blind_depth = match depth {
        HoleDepth::Blind { depth } => {
            length("depth.depth", *depth)?;
            *depth
        }
        HoleDepth::Through => f64::INFINITY,
    };
    match style {
        HoleStyle::Simple => Ok(()),
        HoleStyle::Counterbore { diameter: bore, depth } => {
            length("style.diameter", *bore)?;
            length("style.depth", *depth)?;
            ensure(*bore > diameter, "style.diameter", "must be larger than the hole diameter")?;
            ensure(*depth < blind_depth, "style.depth", "must be less than the hole depth")
        }
        HoleStyle::Countersink { diameter: sink, angle } => {
            length("style.diameter", *sink)?;
            ensure(*sink > diameter, "style.diameter", "must be larger than the hole diameter")?;
            ensure(*angle > 0.0 && *angle < 180.0, "style.angle", "must be above 0 and below 180 degrees")
        }
    }
}

fn shapes(scope: Scope<'_>, field: &str, shapes: &[ShapeRef], kind: ShapeKind) -> Check {
    ensure(!shapes.is_empty(), field, "must not be empty")?;
    distinct(field, shapes)?;
    shapes.iter().enumerate().try_for_each(|(index, shape)| scope.shape(&format!("{field}[{index}]"), shape, kind))
}

fn distinct<T: Ord>(field: &str, items: &[T]) -> Check {
    let unique: BTreeSet<&T> = items.iter().collect();
    ensure(unique.len() == items.len(), field, "must not name the same thing twice")
}

fn bodies(scope: Scope<'_>, field: &str, bodies: &[BodyId]) -> Check {
    ensure(!bodies.is_empty(), field, "must name at least one body")?;
    distinct(field, bodies)?;
    bodies.iter().enumerate().try_for_each(|(index, body)| scope.body(&format!("{field}[{index}]"), *body))
}

/// The steps that a pattern or mirror repeats.
fn repeated(scope: Scope<'_>, steps: &[FeatureId]) -> Check {
    if let [step] = steps {
        return scope.repeatable("source", *step);
    }
    ensure(!steps.is_empty(), "source", "must name at least one step")?;
    ensure(steps.len() <= MAX_REPEATED_STEPS, "source", &format!("must name at most {MAX_REPEATED_STEPS} steps"))?;
    distinct("source", steps)?;
    steps.iter().enumerate().try_for_each(|(index, step)| scope.repeatable(&format!("source[{index}]"), *step))
}

fn body_motion(scope: Scope<'_>, motion: &BodyMotion) -> Check {
    match motion {
        BodyMotion::Move { x, y, z } => {
            [("x", x), ("y", y), ("z", z)].into_iter().try_for_each(|(field, value)| coordinate(field, *value))
        }
        BodyMotion::Turn { axis, angle } => {
            scope.axis("axis", axis)?;
            ensure(angle.abs() <= 360.0, "angle", "must be between -360 and 360 degrees")
        }
        BodyMotion::Mirror { plane } => scope.plane("plane", plane),
        BodyMotion::Scale { factor } => {
            let is_usable = (MIN_SCALE..=MAX_SCALE).contains(factor);
            ensure(is_usable, "factor", &format!("must be a number from {MIN_SCALE} to {MAX_SCALE}"))
        }
    }
}

fn pattern_count(field: &str, count: u32) -> Check {
    if (1..=MAX_PATTERN_COUNT).contains(&count) {
        return Ok(());
    }
    Err(invalid(field, format!("must be between 1 and {MAX_PATTERN_COUNT}")))
}

/// The name reaches the file system through the project store.
fn file_name(field: &str, name: &str) -> Check {
    let plain = !name.is_empty()
        && name.len() <= 255
        && !name.starts_with('.')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'));
    ensure(plain, field, "must be a plain file name")
}
