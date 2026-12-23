use allsmith_mesh_data::{IndexRange, SceneBody};
use glam::DMat4;

use crate::RenderError;

/// The largest buffer that every WebGPU and WebGL2 device accepts.
const MAX_ARRAY_BYTES: usize = 256 << 20;

/// Rejects a mesh that could read outside its arrays or poison the camera with NaN.
pub(crate) fn check_body(body: &SceneBody) -> Result<(), RenderError> {
    find_problem(body).map_or(Ok(()), |reason| Err(RenderError::BadMesh { body: body.id.clone(), reason }))
}

fn find_problem(body: &SceneBody) -> Option<String> {
    let mesh = &body.mesh;
    let arrays = [
        ("positions", &mesh.positions),
        ("normals", &mesh.normals),
        ("edge positions", &mesh.edge_positions),
        ("transform", &body.transform.to_vec()),
        ("color", &body.color.to_vec()),
    ]
    .map(|(name, values)| (name, values.len(), values.iter().all(|value| value.is_finite())));
    if let Some((name, ..)) = arrays.iter().find(|(.., finite)| !finite) {
        return Some(format!("{name} contain a value that is not finite"));
    }
    if let Some((name, length, _)) = arrays[..3].iter().find(|(_, length, _)| !length.is_multiple_of(3)) {
        return Some(format!("{name} hold {length} numbers, which is not a multiple of 3"));
    }
    let largest = arrays.iter().map(|(_, length, _)| *length).max().unwrap_or(0).max(mesh.indices.len());
    if largest > MAX_ARRAY_BYTES / size_of::<f32>() {
        return Some(format!("an array of {largest} elements is too large"));
    }
    if mesh.positions.is_empty() || mesh.indices.is_empty() {
        return Some("there are no triangles".to_owned());
    }
    if mesh.normals.len() != mesh.positions.len() {
        return Some(format!("{} normals for {} positions", mesh.normals.len() / 3, mesh.positions.len() / 3));
    }
    if !mesh.indices.len().is_multiple_of(3) {
        return Some(format!("{} indices do not form triangles", mesh.indices.len()));
    }
    let vertex_count = mesh.positions.len() / 3;
    if let Some(index) = mesh.indices.iter().find(|index| **index as usize >= vertex_count) {
        return Some(format!("index {index} is out of range for {vertex_count} vertices"));
    }
    if let Some(face) = mesh.faces.iter().position(|range| !holds(range, mesh.indices.len(), 3)) {
        return Some(format!("face {face} is out of range"));
    }
    if let Some(edge) = mesh.edges.iter().position(|range| !holds(range, mesh.edge_positions.len() / 3, 1)) {
        return Some(format!("edge {edge} is out of range"));
    }
    let transform = DMat4::from_cols_array(&body.transform.map(f64::from));
    let is_affine =
        body.transform[3] == 0.0 && body.transform[7] == 0.0 && body.transform[11] == 0.0 && body.transform[15] == 1.0;
    let determinant = transform.determinant();
    if !is_affine || determinant == 0.0 || !determinant.recip().is_finite() {
        return Some("the transform cannot be inverted".to_owned());
    }
    None
}

fn holds(range: &IndexRange, length: usize, step: u32) -> bool {
    range.start.is_multiple_of(step)
        && range.count.is_multiple_of(step)
        && (range.start as usize).checked_add(range.count as usize).is_some_and(|end| end <= length)
}
