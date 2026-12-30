use allsmith_doc_model::{DimensionTarget, Feature, Transform};
use allsmith_kernel_proto::{EdgeInfo, FaceInfo, Topology};
use allsmith_shape_refs::{ResolvedShape, names::edge_name, resolve_in};
use glam::{DQuat, DVec3};

use crate::render::PlacedPart;

/// A dimensioned shape as it is now, with the placement of its part.
pub struct Located<'a> {
    pub shape: ResolvedShape<'a>,
    pub placed: Placed,
    /// The steps of its part.
    pub features: &'a [Feature],
    topology: &'a Topology,
}

/// Where a part stands in the model.
#[derive(Debug, Clone, Copy)]
pub struct Placed {
    rotation: DQuat,
    translation: DVec3,
}

impl Placed {
    fn new(transform: &Transform) -> Self {
        Self { rotation: DQuat::from_array(transform.rotation), translation: DVec3::from_array(transform.translation) }
    }

    pub fn point(&self, point: [f64; 3]) -> DVec3 {
        self.rotation * DVec3::from_array(point) + self.translation
    }

    pub fn direction(&self, direction: [f64; 3]) -> Result<DVec3, String> {
        let turned = self.rotation * DVec3::from_array(direction);
        turned.try_normalize().ok_or_else(|| "the measured shape has invalid geometry".to_owned())
    }
}

impl<'a> Located<'a> {
    pub fn name(&self) -> &'a str {
        match self.shape {
            ResolvedShape::Face(face) => &face.reference.name,
            ResolvedShape::Edge(edge) => &edge.reference.name,
        }
    }

    /// All faces of its part.
    pub fn faces(&self) -> impl Iterator<Item = &'a FaceInfo> + use<'a> {
        self.topology.bodies.iter().flat_map(|body| &body.faces)
    }

    /// Another face of its part.
    pub fn beside(&self, face: &'a FaceInfo) -> Self {
        Self { shape: ResolvedShape::Face(face), ..*self }
    }

    /// The edges around a face. They only say where helper lines may start; the value never
    /// depends on them.
    pub fn face_edges(&self) -> Vec<&'a EdgeInfo> {
        let ResolvedShape::Face(face) = self.shape else { return Vec::new() };
        let name = &face.reference.name;
        // An edge also names the faces at its ends as neighbours. Only its own name tells which
        // two it lies between.
        let borders = |edge: &&EdgeInfo| {
            edge.reference.neighbors.iter().any(|other| edge_name(name, other) == edge.reference.name)
        };
        self.topology.bodies.iter().flat_map(|body| &body.edges).filter(borders).collect()
    }
}

/// Finds a dimension's target in the parts that its view shows.
pub fn locate<'a>(target: &DimensionTarget, parts: &[PlacedPart<'a>]) -> Result<Located<'a>, String> {
    let part = parts
        .iter()
        .find(|part| part.instance == target.instance)
        .ok_or("the view no longer shows the part that was measured")?;
    let shape = resolve_in(&target.shape, part.topology).map_err(|error| error.to_string())?;
    Ok(Located { shape, placed: Placed::new(&part.transform), features: part.features, topology: part.topology })
}
