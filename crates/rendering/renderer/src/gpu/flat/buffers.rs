use bytemuck::cast_slice;
use wgpu::{Buffer, BufferUsages, IndexFormat, RenderPass};

use super::pipelines::ShapePipelines;
use crate::gpu::Gpu;

/// Strokes and triangles in graphics memory.
#[derive(Default)]
pub(super) struct ShapeBuffers {
    surface: Option<Surface>,
    strokes: Option<Strokes>,
}

struct Surface {
    corners: Buffer,
    indices: Buffer,
    index_count: u32,
}

struct Strokes {
    ends: Buffer,
    count: u32,
}

impl ShapeBuffers {
    /// Leaves out what is empty, because an empty buffer cannot be bound.
    pub fn new(gpu: &Gpu, strokes: &[[f32; 5]], corners: &[[f32; 2]], triangles: &[[u32; 3]]) -> Self {
        Self {
            surface: (!triangles.is_empty()).then(|| Surface {
                corners: gpu.buffer("corners", cast_slice(corners), BufferUsages::VERTEX),
                indices: gpu.buffer("triangles", cast_slice(triangles), BufferUsages::INDEX),
                index_count: triangles.as_flattened().len() as u32,
            }),
            strokes: (!strokes.is_empty()).then(|| Strokes {
                ends: gpu.buffer("strokes", cast_slice(strokes), BufferUsages::VERTEX),
                count: strokes.len() as u32,
            }),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.surface.is_none() && self.strokes.is_none()
    }

    /// Strokes lie on the surfaces.
    pub fn draw(&self, pass: &mut RenderPass, pipelines: &ShapePipelines) {
        if let Some(surface) = &self.surface {
            pass.set_pipeline(&pipelines.surfaces);
            pass.set_vertex_buffer(0, surface.corners.slice(..));
            pass.set_index_buffer(surface.indices.slice(..), IndexFormat::Uint32);
            pass.draw_indexed(0..surface.index_count, 0, 0..1);
        }
        if let Some(strokes) = &self.strokes {
            pass.set_pipeline(&pipelines.strokes);
            pass.set_vertex_buffer(0, strokes.ends.slice(..));
            pass.draw(0..4, 0..strokes.count);
        }
    }
}

impl Drop for ShapeBuffers {
    /// A browser frees graphics memory only when it collects garbage, which can be much too late.
    fn drop(&mut self) {
        if let Some(surface) = &self.surface {
            surface.corners.destroy();
            surface.indices.destroy();
        }
        if let Some(strokes) = &self.strokes {
            strokes.ends.destroy();
        }
    }
}
