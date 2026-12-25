use allsmith_kernel_proto::{BodyMesh, Tolerance};
use allsmith_mesh_data::{IndexRange, Mesh};
use allsmith_occt_bridge::{MeshData, Range};

use crate::{
    error::{Attempt, Result, positive},
    state::Body,
};

pub fn bodies(bodies: &[Body], tolerance: Tolerance) -> Result<Vec<BodyMesh>> {
    bodies.iter().map(|body| Ok(BodyMesh { body: body.id, mesh: mesh(body, tolerance)? })).collect()
}

pub fn mesh(body: &Body, Tolerance { linear, angular }: Tolerance) -> Result<Mesh> {
    positive("the mesh tolerance", linear)?;
    positive("the mesh angle", angular)?;
    Ok(from_data(body.solid.shape.tessellate(linear, angular).attempt("a body could not be tessellated")?))
}

pub fn from_data(data: MeshData) -> Mesh {
    let MeshData { positions, normals, indices, faces, edge_positions, edges } = data;
    Mesh { positions, normals, indices, faces: ranges(&faces), edge_positions, edges: ranges(&edges) }
}

fn ranges(ranges: &[Range]) -> Vec<IndexRange> {
    ranges.iter().map(|range| IndexRange { start: range.start, count: range.count }).collect()
}
