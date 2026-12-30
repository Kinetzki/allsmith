//! The port to whatever draws the project.

use std::sync::{Mutex, PoisonError};

use allsmith_flat_scene::FlatScene;
use allsmith_mesh_data::SceneBody;
use allsmith_renderer::{OffscreenRenderer, RenderError, Section, ViewSpec};

pub trait ModelRenderer: Send + Sync {
    /// Cut open at the section, if there is one.
    fn render_png(
        &self,
        scene: &[SceneBody],
        view: &ViewSpec,
        section: Option<Section>,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, RenderError>;
    /// The scene's own view, which shows more on the sides that the picture is too long for.
    fn render_flat_png(&self, scene: &FlatScene, width: u32, height: u32) -> Result<Vec<u8>, RenderError>;
}

impl ModelRenderer for OffscreenRenderer {
    fn render_png(
        &self,
        scene: &[SceneBody],
        view: &ViewSpec,
        section: Option<Section>,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, RenderError> {
        self.render_section_png(scene, view, section, width, height)
    }

    fn render_flat_png(&self, scene: &FlatScene, width: u32, height: u32) -> Result<Vec<u8>, RenderError> {
        Self::render_flat_png(self, scene, width, height)
    }
}

/// Starts the graphics device for the first picture and keeps it. Most agent sessions never need
/// one, and a computer without graphics must still run every other tool.
#[derive(Default)]
pub struct LazyRenderer(Mutex<Option<OffscreenRenderer>>);

impl LazyRenderer {
    fn with<T>(&self, draw: impl FnOnce(&OffscreenRenderer) -> Result<T, RenderError>) -> Result<T, RenderError> {
        let mut started = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        draw(match &mut *started {
            Some(renderer) => renderer,
            none => none.insert(OffscreenRenderer::new()?),
        })
    }
}

impl ModelRenderer for LazyRenderer {
    fn render_png(
        &self,
        scene: &[SceneBody],
        view: &ViewSpec,
        section: Option<Section>,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, RenderError> {
        self.with(|renderer| renderer.render_section_png(scene, view, section, width, height))
    }

    fn render_flat_png(&self, scene: &FlatScene, width: u32, height: u32) -> Result<Vec<u8>, RenderError> {
        self.with(|renderer| renderer.render_flat_png(scene, width, height))
    }
}
