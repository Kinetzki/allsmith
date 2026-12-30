//! Checks on the values of parts, assemblies and drawings.

pub(crate) use allsmith_doc_checks::{
    Check, Within, ensure, invalid, name, optional_name, text, unique_ids, unused_id,
};

use crate::{
    Material, ShapeKind, ShapeRef, Transform,
    limits::{MAX_DENSITY, MAX_LENGTH_MM, MAX_SHAPE_NAME_CHARS},
};

/// Rotations typed with a few digits are accepted and normalized when stored.
const ROTATION_TOLERANCE: f64 = 1e-3;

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

pub(crate) fn material(material: &Material) -> Check {
    name("name", &material.name)?;
    if material.density > 0.0 && material.density <= MAX_DENSITY {
        return Ok(());
    }
    Err(invalid("density", format!("must be above 0 and at most {MAX_DENSITY} kg/m³")))
}

pub(crate) fn transform(field: &str, transform: &Transform) -> Check {
    point("translation", &transform.translation).within(field)?;
    let norm = transform.rotation.iter().map(|value| value * value).sum::<f64>().sqrt();
    ensure((norm - 1.0).abs() <= ROTATION_TOLERANCE, "rotation", "must be a unit quaternion [x, y, z, w]").within(field)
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
