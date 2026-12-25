use std::sync::Arc;

use wgpu::{BindGroup, RenderPass};

use super::{buffers::ShapeBuffers, pipelines::Pipelines, uniforms::StyleUniform};
use crate::{
    flat::Shapes,
    gpu::Gpu,
    theme::{Color, HIGHLIGHT_GROWTH},
};

/// Marked shapes in graphics memory.
pub(super) struct UploadedHighlight {
    shapes: Arc<Shapes>,
    buffers: ShapeBuffers,
    style: BindGroup,
}

impl UploadedHighlight {
    pub fn new(gpu: &Gpu, pipelines: &Pipelines, color: Color) -> Self {
        let style = pipelines.uniforms.uniform(gpu, "highlight style", &StyleUniform::new(color, HIGHLIGHT_GROWTH));
        Self { shapes: Arc::default(), buffers: ShapeBuffers::default(), style }
    }

    pub fn upload_changes(&mut self, gpu: &Gpu, shapes: &Arc<Shapes>) {
        if !Arc::ptr_eq(&self.shapes, shapes) {
            self.shapes = Arc::clone(shapes);
            self.buffers = ShapeBuffers::new(gpu, &shapes.strokes, &shapes.corners, &shapes.triangles);
        }
    }

    /// Needs a picture that is opaque everywhere, and leaves one.
    pub fn draw(&self, pass: &mut RenderPass, pipelines: &Pipelines) {
        if !self.buffers.is_empty() {
            pass.set_bind_group(1, &self.style, &[]);
            self.buffers.draw(pass, &pipelines.masks);
            pass.set_pipeline(&pipelines.tint);
            pass.draw(0..3, 0..1);
        }
    }
}
