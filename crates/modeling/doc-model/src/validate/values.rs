//! Checks on single values, and the field paths that errors report.

use std::collections::BTreeSet;

use crate::{
    DocError, ShapeKind, ShapeRef, Transform,
    limits::{MAX_LENGTH_MM, MAX_NAME_CHARS, MAX_SHAPE_NAME_CHARS, MAX_TEXT_CHARS},
    lookup::Identified,
};

pub(crate) type Check = Result<(), DocError>;

/// Rotations typed with a few digits are accepted and normalized when stored.
const ROTATION_TOLERANCE: f64 = 1e-3;

pub(crate) fn invalid(field: impl Into<String>, reason: impl Into<String>) -> DocError {
    DocError::InvalidArgs { field: field.into(), reason: reason.into() }
}

pub(crate) fn ensure(holds: bool, field: &str, reason: &str) -> Check {
    if holds { Ok(()) } else { Err(invalid(field, reason)) }
}

/// Puts the enclosing field in front of the one an error names.
pub(crate) trait Within {
    fn within(self, field: &str) -> Self;
    fn within_item(self, list: &str, index: usize) -> Self;
}

impl<T> Within for Result<T, DocError> {
    fn within(self, field: &str) -> Self {
        self.map_err(|error| nested(field, error))
    }

    fn within_item(self, list: &str, index: usize) -> Self {
        self.map_err(|error| nested(&format!("{list}[{index}]"), error))
    }
}

fn nested(outer: &str, error: DocError) -> DocError {
    match error {
        DocError::InvalidArgs { field, reason } => invalid(format!("{outer}.{field}"), reason),
        other => other,
    }
}

pub(crate) fn finite(field: &str, value: f64) -> Check {
    ensure(value.is_finite(), field, "must be a finite number")
}

pub(crate) fn length(field: &str, value: f64) -> Check {
    if value > 0.0 && value <= MAX_LENGTH_MM {
        return Ok(());
    }
    Err(invalid(field, format!("must be above 0 and at most {MAX_LENGTH_MM} mm")))
}

pub(crate) fn coordinate(field: &str, value: f64) -> Check {
    if value.abs() <= MAX_LENGTH_MM {
        return Ok(());
    }
    Err(invalid(field, format!("must be a number between -{MAX_LENGTH_MM} and {MAX_LENGTH_MM} mm")))
}

pub(crate) fn point(field: &str, coordinates: &[f64]) -> Check {
    coordinates.iter().try_for_each(|value| coordinate(field, *value))
}

pub(crate) fn turn(field: &str, degrees: f64) -> Check {
    ensure(degrees > 0.0 && degrees <= 360.0, field, "must be above 0 and at most 360 degrees")
}

pub(crate) fn transform(field: &str, transform: &Transform) -> Check {
    point("translation", &transform.translation).within(field)?;
    let norm = transform.rotation.iter().map(|value| value * value).sum::<f64>().sqrt();
    ensure((norm - 1.0).abs() <= ROTATION_TOLERANCE, "rotation", "must be a unit quaternion [x, y, z, w]").within(field)
}

pub(crate) fn name(field: &str, value: &str) -> Check {
    ensure(!value.trim().is_empty(), field, "must not be empty")?;
    optional_name(field, value)
}

pub(crate) fn optional_name(field: &str, value: &str) -> Check {
    if value.chars().count() > MAX_NAME_CHARS {
        return Err(invalid(field, format!("must be at most {MAX_NAME_CHARS} characters")));
    }
    ensure(!value.chars().any(char::is_control), field, "must not contain control characters")
}

pub(crate) fn text(field: &str, value: &str) -> Check {
    if value.chars().count() > MAX_TEXT_CHARS {
        return Err(invalid(field, format!("must be at most {MAX_TEXT_CHARS} characters")));
    }
    Ok(())
}

/// Checks only the reference itself, not whether its feature still exists.
pub(crate) fn shape_ref(field: &str, shape: &ShapeRef, kinds: &[ShapeKind]) -> Check {
    let sizes_fit = std::iter::once(&shape.name).chain(&shape.neighbors).all(|name| name.len() <= MAX_SHAPE_NAME_CHARS);
    ensure(sizes_fit, field, "holds a name that is too long")?;
    ensure(!shape.features().is_empty(), field, "must be a reference taken from the model's topology")?;
    ensure(
        kinds.contains(&shape.kind),
        field,
        if kinds == [ShapeKind::Edge] { "must be an edge" } else { "must be a face" },
    )
}

pub(crate) fn unique_ids<T: Identified>(list: &str, items: &[T]) -> Check {
    let mut seen = BTreeSet::new();
    for (index, item) in items.iter().enumerate() {
        if !seen.insert(item.id()) {
            return Err(invalid(format!("{list}[{index}].id"), format!("repeats the {} id {}", T::WHAT, item.id())));
        }
    }
    Ok(())
}

pub(crate) fn unused_id<T: Identified>(field: &str, items: &[T], id: T::Id) -> Check {
    if items.iter().any(|item| item.id() == id) {
        return Err(invalid(field, format!("the {} id {id} is already in use", T::WHAT)));
    }
    Ok(())
}
