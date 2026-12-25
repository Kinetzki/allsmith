use std::{collections::HashMap, mem::take, sync::Arc};

use allsmith_flat_scene::Piece;
use wgpu::{BindGroup, Buffer, RenderPass};

use super::{
    buffers::ShapeBuffers,
    pipelines::{Pipelines, ShapePipelines},
    uniforms::StyleUniform,
};
use crate::gpu::Gpu;

/// Pieces in graphics memory, in the order they are drawn.
#[derive(Default)]
pub(super) struct UploadedPieces(Vec<UploadedPiece>);

struct UploadedPiece {
    piece: Arc<Piece>,
    buffers: ShapeBuffers,
    style_buffer: Buffer,
    style: BindGroup,
}

impl UploadedPieces {
    pub fn upload_changes(&mut self, gpu: &Gpu, pipelines: &Pipelines, pieces: &[&Arc<Piece>]) {
        let is_same = |(known, piece): (&UploadedPiece, &&Arc<Piece>)| Arc::ptr_eq(&known.piece, piece);
        if self.0.len() == pieces.len() && self.0.iter().zip(pieces).all(is_same) {
            return;
        }
        let mut known: HashMap<*const Piece, UploadedPiece> =
            take(&mut self.0).into_iter().map(|uploaded| (Arc::as_ptr(&uploaded.piece), uploaded)).collect();
        let upload = |piece: &&Arc<Piece>| {
            let kept = known.remove(&Arc::as_ptr(piece));
            kept.unwrap_or_else(|| UploadedPiece::new(gpu, pipelines, Arc::clone(piece)))
        };
        self.0 = pieces.iter().map(upload).collect();
    }

    pub fn draw(&self, pass: &mut RenderPass, pipelines: &ShapePipelines) {
        for piece in &self.0 {
            pass.set_bind_group(1, &piece.style, &[]);
            piece.buffers.draw(pass, pipelines);
        }
    }
}

impl UploadedPiece {
    fn new(gpu: &Gpu, pipelines: &Pipelines, piece: Arc<Piece>) -> Self {
        let color = piece.color.map(|channel| f32::from(channel) / 255.0);
        let (style_buffer, style) =
            pipelines.uniforms.uniform_buffer(gpu, "piece style", &StyleUniform::new(color, 0.0));
        let buffers = ShapeBuffers::new(gpu, &piece.strokes, &piece.corners, &piece.triangles);
        Self { piece, buffers, style_buffer, style }
    }
}

impl Drop for UploadedPiece {
    fn drop(&mut self) {
        self.style_buffer.destroy();
    }
}
