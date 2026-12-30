use crate::{BodyPair, Bounds, Distance, MeshData, OcctError, PlacedShape, Shape, ffi::bridge};

/// A body that keeps its triangles, for storing them and for finding bodies close to each other. A single face or
/// edge can be measured like one. It is a copy, because `Shape::tessellate` throws away the triangles of a shape.
#[derive(Clone)]
pub struct Meshed(Shape);

impl Meshed {
    /// `angular` is in degrees. A face that cannot be meshed has no triangles.
    pub fn new(body: &Shape, linear: f64, angular: f64) -> Result<Self, OcctError> {
        Ok(Self(Shape(bridge::meshed(&body.0, linear, angular)?)))
    }

    /// A copy without the triangles, with the same order of faces.
    pub fn plain(&self) -> Result<Shape, OcctError> {
        Ok(Shape(bridge::without_triangles(&self.0.0)?))
    }

    pub(crate) fn placed(&self, matrix: [f64; 12]) -> PlacedShape {
        PlacedShape { shape: self.0.clone(), name: String::new(), matrix }
    }
}

/// The triangles of all bodies in one mesh, without lines for edges. Faces come in the order of
/// `Shape::faces`, body after body.
pub fn stored_mesh(bodies: &[Meshed]) -> Result<MeshData, OcctError> {
    Ok(bridge::stored_mesh(&operands(bodies))?)
}

/// The bodies with their triangles in OCCT's binary form.
pub fn write_meshed(bodies: &[Meshed]) -> Result<Vec<u8>, OcctError> {
    Ok(bridge::write_meshed(&operands(bodies))?.as_bytes().to_vec())
}

/// OCCT trusts the numbers in the bytes, so make sure that they are what `write_meshed` returned.
pub fn read_meshed(bytes: &[u8]) -> Result<Vec<Meshed>, OcctError> {
    Ok(Shape::from_operands(bridge::read_meshed(bytes)?).into_iter().map(Meshed).collect())
}

/// A box around the bodies. It is a little larger than they are.
pub fn bounds(bodies: &[Meshed]) -> Result<Bounds, OcctError> {
    Ok(bridge::bounds(&operands(bodies))?)
}

/// Bodies whose triangles come closer to each other than `tolerance`, and bodies that lie inside
/// another. `matrix` holds the first three rows of the rigid placement of `second`. With a
/// tolerance above what the triangles stray from the surfaces, no bodies that share volume are
/// missing.
pub fn near_bodies(
    first: &[Meshed],
    second: &[Meshed],
    matrix: &[f64; 12],
    tolerance: f64,
) -> Result<Vec<BodyPair>, OcctError> {
    Ok(bridge::near_bodies(&operands(first), &operands(second), matrix, tolerance)?)
}

/// Where both sides come closest to each other, unless that is further than `limit`. Bodies must not share volume. A
/// single face or edge may go through the other side or lie in it, and then the distance is 0. `matrix` is as for
/// `near_bodies`, and the points are where `first` is. The distance is exact: the triangles, which stray from the
/// surfaces of both sides together by up to `strays`, only tell where to look.
pub fn nearest(
    first: &[Meshed],
    second: &[Meshed],
    matrix: &[f64; 12],
    limit: f64,
    strays: f64,
) -> Result<Option<Distance>, OcctError> {
    let closest = bridge::nearest(&operands(first), &operands(second), matrix, limit, strays)?;
    Ok(closest.length.is_finite().then_some(closest))
}

fn operands(bodies: &[Meshed]) -> Vec<bridge::Operand> {
    Shape::operands(bodies.iter().map(|body| &body.0))
}
