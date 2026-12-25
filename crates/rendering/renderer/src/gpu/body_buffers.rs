use bytemuck::bytes_of;
use wgpu::{BindGroup, Buffer};

use super::{Gpu, recipe::UniformLayout, uniforms::BodyUniform};
use crate::scene::Body;

/// What a body has of its own in graphics memory.
pub(super) struct BodyBuffers {
    revision: u64,
    buffer: Buffer,
    pub uniform: BindGroup,
}

impl BodyBuffers {
    pub fn new(gpu: &Gpu, uniforms: &UniformLayout, body: &Body) -> Self {
        let (buffer, uniform) = uniforms.uniform_buffer(gpu, "body", &BodyUniform::new(body));
        Self { revision: body.revision, buffer, uniform }
    }

    pub fn upload_changes(&mut self, gpu: &Gpu, body: &Body) {
        if self.revision != body.revision {
            self.revision = body.revision;
            gpu.queue.write_buffer(&self.buffer, 0, bytes_of(&BodyUniform::new(body)));
        }
    }
}

impl Drop for BodyBuffers {
    /// A browser does not free the buffers of removed bodies in time by itself.
    fn drop(&mut self) {
        self.buffer.destroy();
    }
}
