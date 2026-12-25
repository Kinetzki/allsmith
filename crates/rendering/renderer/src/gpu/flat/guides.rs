use std::sync::Arc;

use bytemuck::cast_slice;
use wgpu::{Buffer, BufferUsages, RenderPass, RenderPipeline};

use crate::{flat::GuideStroke, gpu::Gpu};

/// Guides in graphics memory.
#[derive(Default)]
pub(super) struct UploadedGuides {
    strokes: Arc<[GuideStroke]>,
    /// Absent without strokes, because an empty buffer cannot be bound.
    buffer: Option<Buffer>,
}

impl UploadedGuides {
    pub fn upload_changes(&mut self, gpu: &Gpu, strokes: &Arc<[GuideStroke]>) {
        if !Arc::ptr_eq(&self.strokes, strokes) {
            let upload = || gpu.buffer("guides", cast_slice(strokes), BufferUsages::VERTEX);
            *self = Self { strokes: Arc::clone(strokes), buffer: (!strokes.is_empty()).then(upload) };
        }
    }

    pub fn draw(&self, pass: &mut RenderPass, pipeline: &RenderPipeline) {
        if let Some(buffer) = &self.buffer {
            pass.set_pipeline(pipeline);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..4, 0..self.strokes.len() as u32);
        }
    }
}

impl Drop for UploadedGuides {
    /// They change with every move of the pointer, and a browser does not free them in time by itself.
    fn drop(&mut self) {
        if let Some(buffer) = &self.buffer {
            buffer.destroy();
        }
    }
}
