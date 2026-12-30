use cxx::SharedPtr;

use crate::{
    EdgeData, FaceData, Measures, MeshData, OcctError,
    ffi::bridge::{self, Operand, Placed},
};

/// An immutable shape. Clones share the same geometry.
#[derive(Clone)]
pub struct Shape(pub(crate) SharedPtr<bridge::Shape>);

impl Shape {
    /// Much cheaper than describing the faces.
    pub fn face_count(&self) -> usize {
        bridge::face_count(&self.0) as usize
    }

    pub fn faces(&self) -> Result<Vec<FaceData>, OcctError> {
        Ok(bridge::describe_faces(&self.0)?)
    }

    /// Skips seams of round faces and edges collapsed to a point.
    pub fn edges(&self) -> Result<Vec<EdgeData>, OcctError> {
        Ok(bridge::describe_edges(&self.0)?)
    }

    /// One of the `faces` as a shape of its own.
    pub fn face(&self, index: usize) -> Result<Self, OcctError> {
        Ok(Self(bridge::face_of(&self.0, index as u32)?))
    }

    /// One of the `edges` as a shape of its own.
    pub fn edge(&self, index: usize) -> Result<Self, OcctError> {
        Ok(Self(bridge::edge_of(&self.0, index as u32)?))
    }

    pub fn measure(&self) -> Result<Measures, OcctError> {
        Ok(bridge::measure(&self.0)?)
    }

    /// Faces and edges come in the order of `faces` and `edges`. `angular` is in degrees.
    pub fn tessellate(&self, linear: f64, angular: f64) -> Result<MeshData, OcctError> {
        Ok(bridge::tessellate(&self.0, linear, angular)?)
    }

    pub(crate) fn operands<'a>(shapes: impl IntoIterator<Item = &'a Shape>) -> Vec<Operand> {
        shapes.into_iter().map(|shape| Operand { shape: shape.0.clone() }).collect()
    }

    pub(crate) fn from_operands(operands: Vec<Operand>) -> Vec<Shape> {
        operands.into_iter().map(|operand| Shape(operand.shape)).collect()
    }
}

/// A shape with a name and a rigid placement: the first three rows of its matrix.
#[derive(Clone)]
pub struct PlacedShape {
    pub shape: Shape,
    pub name: String,
    pub matrix: [f64; 12],
}

impl PlacedShape {
    pub(crate) fn to_ffi(items: &[Self]) -> Vec<Placed> {
        items
            .iter()
            .map(|item| Placed { shape: item.shape.0.clone(), name: item.name.clone(), matrix: item.matrix })
            .collect()
    }
}
