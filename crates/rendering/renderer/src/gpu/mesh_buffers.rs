use std::ops::Range;

use bytemuck::cast_slice;
use wgpu::{Buffer, BufferUsages, IndexFormat, RenderPass};

use super::{Gpu, vertices::Vertices};
use crate::{scene::Shape, spatial::segments};

/// The size of an edge segment: its start and end point.
const SEGMENT_SIZE: u64 = size_of::<[f32; 6]>() as u64;

/// A shape in graphics memory, for all bodies that have it.
pub(super) struct MeshBuffers {
    positions: Buffer,
    normals: Buffer,
    colors: Buffer,
    indices: Buffer,
    index_count: u32,
    faces: Vec<Range<u32>>,
    segments: Buffer,
    /// The segments of each edge.
    edges: Vec<Range<u32>>,
}

impl MeshBuffers {
    pub fn new(gpu: &Gpu, shape: &Shape) -> Self {
        let mesh = shape.mesh();
        let vertices = Vertices::of(&shape.source);
        let points: Vec<[f32; 6]> =
            segments(mesh).map(|segment| bytemuck::cast([segment.start.to_array(), segment.end.to_array()])).collect();
        let mut end = 0;
        let edges = mesh.edges.iter().map(|edge| {
            let start = end;
            end += edge.count.saturating_sub(1);
            start..end
        });
        Self {
            positions: gpu.buffer("positions", cast_slice(&vertices.positions), BufferUsages::VERTEX),
            normals: gpu.buffer("normals", cast_slice(&vertices.normals), BufferUsages::VERTEX),
            colors: gpu.buffer("colors", cast_slice(&vertices.colors), BufferUsages::VERTEX),
            indices: gpu.buffer("indices", cast_slice(&vertices.indices), BufferUsages::INDEX),
            index_count: mesh.indices.len() as u32,
            faces: mesh.faces.iter().map(|face| face.start..face.start + face.count).collect(),
            segments: gpu.buffer("edge segments", cast_slice(&points), BufferUsages::VERTEX),
            edges: edges.collect(),
        }
    }

    /// For `draw_faces` and `draw_face`.
    pub fn bind_faces(&self, pass: &mut RenderPass) {
        pass.set_vertex_buffer(0, self.positions.slice(..));
        pass.set_vertex_buffer(1, self.normals.slice(..));
        pass.set_vertex_buffer(2, self.colors.slice(..));
        pass.set_index_buffer(self.indices.slice(..), IndexFormat::Uint32);
    }

    pub fn draw_faces(&self, pass: &mut RenderPass) {
        pass.draw_indexed(0..self.index_count, 0, 0..1);
    }

    /// Draws nothing when there is no such face.
    pub fn draw_face(&self, pass: &mut RenderPass, face: u32) {
        if let Some(range) = self.faces.get(face as usize).filter(|range| !range.is_empty()) {
            pass.draw_indexed(range.clone(), 0, 0..1);
        }
    }

    pub fn has_edges(&self) -> bool {
        self.segment_count() > 0
    }

    pub fn draw_edges(&self, pass: &mut RenderPass) {
        self.draw_segments(pass, 0..self.segment_count());
    }

    /// Draws nothing when there is no such edge.
    pub fn draw_edge(&self, pass: &mut RenderPass, edge: u32) {
        if let Some(range) = self.edges.get(edge as usize) {
            self.draw_segments(pass, range.clone());
        }
    }

    fn segment_count(&self) -> u32 {
        self.edges.last().map_or(0, |edge| edge.end)
    }

    fn draw_segments(&self, pass: &mut RenderPass, range: Range<u32>) {
        if !range.is_empty() {
            // WebGL2 cannot start at a later instance, so the buffer is bound at an offset instead.
            pass.set_vertex_buffer(0, self.segments.slice(u64::from(range.start) * SEGMENT_SIZE..));
            pass.draw(0..4, 0..range.len() as u32);
        }
    }
}

impl Drop for MeshBuffers {
    /// A browser does not free the buffers of changed bodies in time by itself.
    fn drop(&mut self) {
        for buffer in [&self.positions, &self.normals, &self.colors, &self.indices, &self.segments] {
            buffer.destroy();
        }
    }
}
