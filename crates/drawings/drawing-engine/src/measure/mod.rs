//! Dimension values, measured on the 3D model. The drawn lines play no part here.
//!
//! Distances leave out what lies along the line of sight, so that the number fits the line that it
//! stands on. Isometric views show no direction at its true length, so they keep all of it.

mod angle;
mod circle;
mod distance;
mod outline;
mod target;

pub use angle::Corner;
pub use circle::Circle;
pub use distance::Anchor;

use allsmith_doc_model::{DimensionKind, DisplayUnits};
use glam::DVec3;

use crate::{
    number::{format_angle, format_length},
    render::PlacedPart,
};
use target::locate;

/// Shapes closer to parallel than this, in radians, count as parallel.
const PARALLEL: f64 = 1e-5;
const SAME_POINT: f64 = 1e-6;

pub struct Measurement {
    /// Millimetres or degrees.
    pub value: f64,
    pub text: String,
    pub subject: Subject,
}

/// The model geometry that the dimension's lines point at.
pub enum Subject {
    Distance([Anchor; 2]),
    Radius(Circle),
    Diameter(Circle),
    Angle(Corner),
}

/// Measures the current model, or says why there is nothing to measure. `depth` is the direction
/// that distances leave out.
pub fn measure(
    kind: &DimensionKind,
    units: DisplayUnits,
    parts: &[PlacedPart<'_>],
    depth: Option<DVec3>,
) -> Result<Measurement, String> {
    let measurement = match kind {
        DimensionKind::Linear { a, b: None } => {
            let (value, ends) = distance::length(&locate(a, parts)?, depth)?;
            Measurement { value, text: format_length(value, units), subject: Subject::Distance(ends) }
        }
        DimensionKind::Linear { a, b: Some(b) } => {
            let (value, ends) = distance::between(&locate(a, parts)?, &locate(b, parts)?, depth)?;
            Measurement { value, text: format_length(value, units), subject: Subject::Distance(ends) }
        }
        DimensionKind::Radial { edge } => {
            let circle = circle::of(&locate(edge, parts)?)?;
            let value = circle.radius;
            Measurement { value, text: format!("R{}", format_length(value, units)), subject: Subject::Radius(circle) }
        }
        DimensionKind::Diameter { edge } => {
            let circle = circle::of(&locate(edge, parts)?)?;
            let value = circle.radius * 2.0;
            Measurement {
                value, text: format!("⌀{}", format_length(value, units)), subject: Subject::Diameter(circle)
            }
        }
        DimensionKind::Angle { a, b } => {
            let (value, corner) = angle::between(&locate(a, parts)?, &locate(b, parts)?)?;
            Measurement { value, text: format!("{}°", format_angle(value)), subject: Subject::Angle(corner) }
        }
    };
    if measurement.value.is_finite() {
        Ok(measurement)
    } else {
        Err("the measured shape has invalid geometry".to_owned())
    }
}
