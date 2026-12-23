use std::collections::BTreeSet;

use allsmith_doc_model::{ShapeKind, ShapeRef};
use allsmith_kernel_proto::{EdgeInfo, FaceInfo, Topology};
use thiserror::Error;

use crate::names::is_one_of_several;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum RefError {
    #[error("the referenced shape no longer exists")]
    Lost,
    #[error("the reference now matches several shapes")]
    Ambiguous,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ResolvedShape<'a> {
    Face(&'a FaceInfo),
    Edge(&'a EdgeInfo),
}

/// Picks the candidate that `reference` means, or says why none can be picked.
/// Never guesses between equally good matches.
///
/// A shape that had its name to itself, then and now, is found by name alone: its neighbours
/// may change freely when dimensions change or features are added. A shape that shared its name
/// with others is only found while its neighbours are the same, even if it is the last one
/// left, because the one left may be another piece.
pub fn resolve(reference: &ShapeRef, candidates: &[&ShapeRef]) -> Result<usize, RefError> {
    let has_name = |shape: &ShapeRef| shape.kind == reference.kind && shape.name == reference.name;
    let matches: Vec<usize> = (0..candidates.len()).filter(|i| has_name(candidates[*i])).collect();
    let mut same_place = matches.iter().filter(|i| neighbor_set(candidates[**i]) == neighbor_set(reference));

    match (matches.as_slice(), same_place.next(), same_place.next()) {
        ([], ..) => Err(RefError::Lost),
        ([only], None, _) if !is_one_of_several(reference) => Ok(*only),
        ([_], None, _) => Err(RefError::Lost),
        (_, Some(index), None) => Ok(*index),
        _ => Err(RefError::Ambiguous),
    }
}

pub fn resolve_in<'a>(reference: &ShapeRef, topology: &'a Topology) -> Result<ResolvedShape<'a>, RefError> {
    match reference.kind {
        ShapeKind::Face => {
            let faces: Vec<&FaceInfo> = topology.bodies.iter().flat_map(|body| &body.faces).collect();
            let candidates: Vec<&ShapeRef> = faces.iter().map(|face| &face.reference).collect();
            resolve(reference, &candidates).map(|index| ResolvedShape::Face(faces[index]))
        }
        ShapeKind::Edge => {
            let edges: Vec<&EdgeInfo> = topology.bodies.iter().flat_map(|body| &body.edges).collect();
            let candidates: Vec<&ShapeRef> = edges.iter().map(|edge| &edge.reference).collect();
            resolve(reference, &candidates).map(|index| ResolvedShape::Edge(edges[index]))
        }
    }
}

/// The neighbours without the mark for a shared name, which the last piece left does not carry.
fn neighbor_set(shape: &ShapeRef) -> BTreeSet<&str> {
    shape.neighbors.iter().map(String::as_str).filter(|name| *name != shape.name).collect()
}
