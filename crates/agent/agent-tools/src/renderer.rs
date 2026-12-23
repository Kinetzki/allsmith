//! The port to whatever draws the model.

use std::sync::{Mutex, PoisonError};

use allsmith_mesh_data::SceneBody;
use allsmith_renderer::{OffscreenRenderer, RenderError, ViewSpec};

pub trait ModelRenderer: Send + Sync {
    fn render_png(&self, scene: &[SceneBody], view: &ViewSpec, width: u32, height: u32)
    -> Result<Vec<u8>, RenderError>;
}

impl ModelRenderer for OffscreenRenderer {
    fn render_png(
        &self,
        scene: &[SceneBody],
        view: &ViewSpec,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, RenderError> {
        Self::render_png(self, scene, view, width, height)
    }
}

/// Starts the graphics device for the first picture and keeps it. Most agent sessions never need
/// one, and a computer without graphics must still run every other tool.
#[derive(Default)]
pub struct LazyRenderer(Mutex<Option<OffscreenRenderer>>);

impl ModelRenderer for LazyRenderer {
    fn render_png(
        &self,
        scene: &[SceneBody],
        view: &ViewSpec,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, RenderError> {
        let mut started = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let renderer = match &mut *started {
            Some(renderer) => renderer,
            none => none.insert(OffscreenRenderer::new()?),
        };
        renderer.render_png(scene, view, width, height)
    }
}
