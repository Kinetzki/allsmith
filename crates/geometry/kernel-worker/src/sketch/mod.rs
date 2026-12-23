//! Turns a solved sketch into profiles, paths and points. Pure: no geometry kernel involved.

mod chains;
mod curves;
mod inside;
mod path;
mod regions;
#[cfg(test)]
mod tests;

pub use curves::{direction, range};
pub use path::path;
pub use regions::ProfileOutline;

use allsmith_doc_model::{EntityId, Point2, Sketch, SketchGeometry};
use thiserror::Error;

use crate::error::millimetres;

/// End points this close are one corner. The solver is exact to about 1e-6 mm.
const SAME_POINT: f64 = 1e-5;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum SketchError {
    #[error("the sketch uses a point that it does not contain")]
    MissingPoint,
    #[error("a curve in the sketch has no length")]
    NoLength,
    #[error("the ends of an arc are not at the same distance from its centre")]
    UnevenArc,
    #[error("the sketch has no closed profile")]
    NoProfile,
    #[error("the profile is open at ({:.3}, {:.3})", at[0], at[1])]
    Open { at: Point2 },
    #[error("more than two curves meet at ({:.3}, {:.3}); a profile needs simple closed loops", at[0], at[1])]
    Branch { at: Point2 },
    #[error("the path must be one connected line of curves")]
    BrokenPath,
    #[error("the path must start or end on the plane of the profile; its nearest end is {} away", millimetres(*gap))]
    PathStartsAway { gap: f64 },
    #[error("the path must cross the plane of the profile; it stays {} away from it", millimetres(*gap))]
    PathPassesBy { gap: f64 },
    #[error("the path must lead out of the plane of the profile, not along it")]
    FlatPath,
}

/// The areas enclosed by the sketch's curves, with every loop inside another taken as a hole.
pub fn profile(sketch: &Sketch) -> Result<ProfileOutline, SketchError> {
    let chains = chains::connect(curves::of(sketch)?)?;
    if chains.is_empty() {
        return Err(SketchError::NoProfile);
    }
    if let Some(open) = chains.iter().find(|chain| !chain.is_closed) {
        return Err(SketchError::Open { at: open.start() });
    }
    Ok(regions::nest(chains))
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

/// The ends of a line, which may be construction geometry.
pub fn line(sketch: &Sketch, id: EntityId) -> Option<(Point2, Point2)> {
    curves::line(sketch, id)
}

/// Checks that every curve has its points, so later features can rely on it.
pub fn check(sketch: &Sketch) -> Result<(), SketchError> {
    curves::check(sketch)
}

fn distance(a: Point2, b: Point2) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
