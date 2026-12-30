//! Dimension values, measured on the 3D model. The drawn lines play no part here.
//!
//! Distances leave out what lies along the line of sight, so that the number fits the line that it
//! stands on. Isometric views show no direction at its true length, so they keep all of it.

mod angle;
mod callout;
pub mod circle;
mod distance;
mod outline;
pub mod target;

pub use angle::Corner;
pub use circle::Circle;
pub use distance::Anchor;

use allsmith_doc_model::{Dimension, DimensionKind, DisplayUnits};
use glam::DVec3;

use crate::{number::Unit, render::PlacedPart, text::Row};
use callout::Callout;
use target::locate;

/// Shapes closer to parallel than this, in radians, count as parallel.
const PARALLEL: f64 = 1e-5;
const SAME_POINT: f64 = 1e-6;

pub struct Measurement {
    /// Millimetres or degrees.
    pub value: f64,
    pub rows: Vec<Row>,
    pub subject: Subject,
}

/// The model geometry that the dimension's lines point at.
pub enum Subject {
    Distance([Anchor; 2]),
    Radius(Circle),
    Diameter(Circle),
    Hole(Circle),
    Angle(Corner),
}

/// Measures the current model, or says why there is nothing to measure. `depth` is the direction
/// that distances leave out.
pub fn measure(
    Dimension { kind, tolerance, .. }: &Dimension,
    units: DisplayUnits,
    parts: &[PlacedPart<'_>],
    depth: Option<DVec3>,
) -> Result<Measurement, String> {
    let length = Unit::Length(units);
    let sized = |sign: &str, value: f64, unit: Unit, subject: Subject| {
        let mut row = Row::default();
        row.size(sign, value, unit, *tolerance);
        Measurement { value, rows: vec![row], subject }
    };
    let measurement = match kind {
        DimensionKind::Linear { a, b: None } => {
            let (value, ends) = distance::length(&locate(a, parts)?, depth)?;
            sized("", value, length, Subject::Distance(ends))
        }
        DimensionKind::Linear { a, b: Some(b) } => {
            let (value, ends) = distance::between(&locate(a, parts)?, &locate(b, parts)?, depth)?;
            sized("", value, length, Subject::Distance(ends))
        }
        DimensionKind::Radial { edge } => {
            let circle = circle::of(&locate(edge, parts)?)?;
            sized("R", circle.radius, length, Subject::Radius(circle))
        }
        DimensionKind::Diameter { edge } => {
            let circle = circle::of(&locate(edge, parts)?)?;
            sized("⌀", circle.radius * 2.0, length, Subject::Diameter(circle))
        }
        DimensionKind::Hole { edge } => {
            let Callout { diameter, rows, circle } = callout::of(&locate(edge, parts)?, units, *tolerance)?;
            Measurement { value: diameter, rows, subject: Subject::Hole(circle) }
        }
        DimensionKind::Angle { a, b } => {
            let (value, corner) = angle::between(&locate(a, parts)?, &locate(b, parts)?)?;
            sized("", value, Unit::Degrees, Subject::Angle(corner))
        }
    };
    if measurement.value.is_finite() {
        Ok(measurement)
    } else {
        Err("the measured shape has invalid geometry".to_owned())
    }
}
