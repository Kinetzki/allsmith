use cxx::Exception;

use crate::{
    BooleanKind, Frame, OcctError, Origin, Region, Segment, Shape, Spiral,
    ffi::bridge::{self, Traced},
};

/// A new shape and where its faces came from. A face without an origin is possible: OCCT does
/// not explain every patch it adds.
pub struct Built {
    pub shape: Shape,
    pub origins: Vec<Origin>,
}

fn built(result: Result<Traced, Exception>) -> Result<Built, OcctError> {
    let traced = result?;
    Ok(Built { shape: Shape(traced.shape), origins: traced.origins })
}

/// Planar faces ready to be swept. `edges[i]` is the shape's edge made from the i-th segment,
/// counted through all regions and loops.
pub struct Profile {
    pub shape: Shape,
    pub edges: Vec<u32>,
}

pub fn profile(frame: &Frame, regions: &[Region]) -> Result<Profile, OcctError> {
    let made = bridge::make_profile(frame, regions)?;
    Ok(Profile { shape: Shape(made.shape), edges: made.edges })
}

/// One connected line of segments, given in order.
pub fn path(frame: &Frame, segments: &[Segment]) -> Result<Shape, OcctError> {
    Ok(Shape(bridge::make_path(frame, segments)?))
}

pub fn extrude(profile: &Shape, vector: [f64; 3]) -> Result<Built, OcctError> {
    built(bridge::extrude(&profile.0, &vector))
}

pub fn revolve(profile: &Shape, origin: [f64; 3], direction: [f64; 3], degrees: f64) -> Result<Built, OcctError> {
    built(bridge::revolve(&profile.0, &origin, &direction, degrees))
}

pub fn sweep(profile: &Shape, path: &Shape) -> Result<Built, OcctError> {
    built(bridge::sweep(&profile.0, &path.0))
}

/// Sweeps a profile along a spiral. It has to lie in the half plane from the axis through the spiral's beginning, and
/// stays upright on the way. `around` of a side tells its turn, counted from 0. The turns must not touch each other.
pub fn coil(profile: &Shape, spiral: &Spiral) -> Result<Built, OcctError> {
    built(bridge::coil(&profile.0, spiral))
}

pub fn loft(profiles: &[Shape], ruled: bool) -> Result<Built, OcctError> {
    built(bridge::loft(&Shape::operands(profiles), ruled))
}

/// `None` when nothing is left, for example where two bodies only touch.
pub fn boolean(target: &Shape, tools: &[Shape], kind: BooleanKind) -> Result<Option<Built>, OcctError> {
    let result = built(bridge::boolean(&target.0, &Shape::operands(tools), kind))?;
    Ok((result.shape.face_count() > 0).then_some(result))
}

/// Merges neighbouring faces that lie on one surface, except across `kept_edges`.
pub fn unify(shape: &Shape, kept_edges: &[u32]) -> Result<Built, OcctError> {
    built(bridge::unify(&shape.0, kept_edges))
}

pub fn fillet(body: &Shape, edges: &[u32], radius: f64) -> Result<Built, OcctError> {
    built(bridge::fillet(&body.0, edges, radius))
}

pub fn chamfer(body: &Shape, edges: &[u32], distance: f64) -> Result<Built, OcctError> {
    built(bridge::chamfer(&body.0, edges, distance))
}

/// `second` is measured on the face `on`, which has to be at each of the edges, and `distance` on the other faces.
pub fn uneven_chamfer(body: &Shape, edges: &[u32], distance: f64, on: u32, second: f64) -> Result<Built, OcctError> {
    built(bridge::uneven_chamfer(&body.0, edges, distance, on, second))
}

/// Hollows the body and removes the faces `openings`. Walls that go `outward` lie around the body instead of in it.
pub fn shell(body: &Shape, openings: &[u32], thickness: f64, outward: bool) -> Result<Built, OcctError> {
    built(bridge::shell(&body.0, openings, thickness, outward))
}

/// `matrix` holds the first three rows of a rotation, translation or mirror image, which may also be even larger or
/// smaller.
pub fn transformed(shape: &Shape, matrix: &[f64; 12]) -> Result<Built, OcctError> {
    built(bridge::transformed(&shape.0, matrix))
}

/// Several shapes as one, without joining them. Faces are numbered part after part.
pub fn compound(parts: &[Shape]) -> Result<Shape, OcctError> {
    Ok(Shape(bridge::compound(&Shape::operands(parts))?))
}
