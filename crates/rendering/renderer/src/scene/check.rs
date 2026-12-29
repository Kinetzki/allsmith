use allsmith_mesh_data::{IndexRange, SceneBody, SceneShape};
use glam::DMat4;

/// The largest buffer that every WebGPU and WebGL2 device accepts.
pub(crate) const MAX_ARRAY_BYTES: usize = 256 << 20;

/// Rejects a shape that could read outside its arrays or poison the camera with NaN. Fails with the reason.
pub(super) fn check_shape(shape: &SceneShape) -> Result<(), String> {
    let mesh = shape.mesh();
    let arrays = [("positions", &mesh.positions), ("normals", &mesh.normals), ("edge positions", &mesh.edge_positions)];
    for (name, values) in arrays {
        check_finite(name, values)?;
        if !values.len().is_multiple_of(3) {
            return Err(format!("{name} hold {} numbers, which is not a multiple of 3", values.len()));
        }
    }
    let largest = arrays.iter().map(|(_, values)| values.len()).max().unwrap_or(0).max(mesh.indices.len());
    if largest > MAX_ARRAY_BYTES / size_of::<f32>() {
        return Err(format!("an array of {largest} elements is too large"));
    }
    if mesh.positions.is_empty() || mesh.indices.is_empty() {
        return Err("there are no triangles".to_owned());
    }
    if mesh.normals.len() != mesh.positions.len() {
        return Err(format!("{} normals for {} positions", mesh.normals.len() / 3, mesh.positions.len() / 3));
    }
    if !mesh.indices.len().is_multiple_of(3) {
        return Err(format!("{} indices do not form triangles", mesh.indices.len()));
    }
    let vertex_count = mesh.positions.len() / 3;
    if let Some(index) = mesh.indices.iter().find(|index| **index as usize >= vertex_count) {
        return Err(format!("index {index} is out of range for {vertex_count} vertices"));
    }
    if let Some(face) = mesh.faces.iter().position(|range| !holds(range, mesh.indices.len(), 3)) {
        return Err(format!("face {face} is out of range"));
    }
    if let Some(edge) = mesh.edges.iter().position(|range| !holds(range, mesh.edge_positions.len() / 3, 1)) {
        return Err(format!("edge {edge} is out of range"));
    }
    let (colors, triangles) = (shape.colors(), mesh.indices.len() / 3);
    let colored: u64 = colors.iter().map(|run| u64::from(run.triangles)).sum();
    if !colors.is_empty() && colored != triangles as u64 {
        return Err(format!("colors for {colored} triangles instead of {triangles}"));
    }
    Ok(())
}

/// Rejects what belongs to a body alone. Fails with the reason.
pub(super) fn check_placement(body: &SceneBody) -> Result<(), String> {
    check_finite("transform", &body.transform)?;
    check_finite("color", &body.color)?;
    let transform = DMat4::from_cols_array(&body.transform.map(f64::from));
    let is_affine =
        body.transform[3] == 0.0 && body.transform[7] == 0.0 && body.transform[11] == 0.0 && body.transform[15] == 1.0;
    let determinant = transform.determinant();
    if !is_affine || determinant == 0.0 || !determinant.recip().is_finite() {
        return Err("the transform cannot be inverted".to_owned());
    }
    Ok(())
}

pub(super) fn check_finite(name: &str, values: &[f32]) -> Result<(), String> {
    let is_finite = values.iter().all(|value| value.is_finite());
    if is_finite { Ok(()) } else { Err(format!("{name} contain a value that is not finite")) }
}

fn holds(range: &IndexRange, length: usize, step: u32) -> bool {
    range.start.is_multiple_of(step)
        && range.count.is_multiple_of(step)
        && (range.start as usize).checked_add(range.count as usize).is_some_and(|end| end <= length)
}
