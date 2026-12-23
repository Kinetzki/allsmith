use std::ops::Range;

use bytemuck::cast_slice;
use wgpu::{BindGroup, Buffer, BufferUsages};

use super::{Gpu, pipelines::Pipelines, uniforms::BodyUniform};
use crate::{scene::Body, spatial::segments};

/// A body in graphics memory.
pub(super) struct BodyBuffers {
    pub revision: u64,
    uniform_buffer: Buffer,
    pub uniform: BindGroup,
    pub positions: Buffer,
    pub normals: Buffer,
    pub indices: Buffer,
    pub index_count: u32,
    pub faces: Vec<Range<u32>>,
    /// Start and end point of every segment.
    pub segments: Buffer,
    /// The segments of each edge.
    pub edges: Vec<Range<u32>>,
}

impl BodyBuffers {
    pub fn new(gpu: &Gpu, pipelines: &Pipelines, body: &Body) -> Self {
        let mesh = &body.mesh;
        let points: Vec<[f32; 6]> =
            segments(mesh).map(|segment| bytemuck::cast([segment.start.to_array(), segment.end.to_array()])).collect();
        let mut end = 0;
        let edges = mesh.edges.iter().map(|edge| {
            let start = end;
            end += edge.count.saturating_sub(1);
            start..end
        });
        let (uniform_buffer, uniform) = pipelines.uniform_buffer(gpu, "body", &BodyUniform::new(body));
        Self {
            revision: body.revision,
            uniform_buffer,
            uniform,
            positions: gpu.buffer("positions", cast_slice(&mesh.positions), BufferUsages::VERTEX),
            normals: gpu.buffer("normals", cast_slice(&mesh.normals), BufferUsages::VERTEX),
            indices: gpu.buffer("indices", cast_slice(&mesh.indices), BufferUsages::INDEX),
            index_count: mesh.indices.len() as u32,
            faces: mesh.faces.iter().map(|face| face.start..face.start + face.count).collect(),
            segments: gpu.buffer("edge segments", cast_slice(&points), BufferUsages::VERTEX),
            edges: edges.collect(),
        }
    }

    pub fn segment_count(&self) -> u32 {
        self.edges.last().map_or(0, |edge| edge.end)
    }
}

impl Drop for BodyBuffers {
    /// A browser does not free the buffers of changed bodies in time by itself.
    fn drop(&mut self) {
        for buffer in [&self.uniform_buffer, &self.positions, &self.normals, &self.indices, &self.segments] {
            buffer.destroy();
        }
    }
}
