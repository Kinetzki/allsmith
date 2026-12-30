use std::{
    sync::{Mutex, PoisonError},
    time::Instant,
};

use allsmith_flat_scene::FlatScene;
use allsmith_mesh_data::SceneBody;
use wgpu::{Backends, Instance, InstanceDescriptor, Limits, PowerPreference, RequestAdapterOptions, TextureFormat};

use crate::{
    FlatViewport, RenderError, Section, ViewSpec, Viewport,
    error::MAX_IMAGE_SIZE,
    gpu::{Drawable, FlatPainter, Gpu, Painter},
    image::{encode_png, read_pixels, target_texture},
};

const FORMAT: TextureFormat = TextureFormat::Rgba8Unorm;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Adapter {
    Hardware,
    /// WARP on Windows.
    Software,
}

/// Renders without a window.
pub struct OffscreenRenderer {
    adapters: &'static [Adapter],
    studio: Mutex<Studio>,
}

struct Studio {
    gpu: Gpu,
    painters: Painters,
}

/// One for each kind of view, made when it is first needed.
#[derive(Default)]
struct Painters {
    bodies: Option<Painter>,
    flat: Option<FlatPainter>,
}

/// Where the painter for a kind of view is kept.
type PainterOf<V> = fn(&mut Painters) -> &mut Option<<V as Drawable>::Painter>;

impl OffscreenRenderer {
    pub fn new() -> Result<Self, RenderError> {
        Self::with_adapters(&[Adapter::Hardware, Adapter::Software])
    }

    fn with_adapters(adapters: &'static [Adapter]) -> Result<Self, RenderError> {
        Ok(Self { adapters, studio: Mutex::new(Studio::open(adapters)?) })
    }

    pub fn render_png(
        &self,
        scene: &[SceneBody],
        view: &ViewSpec,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, RenderError> {
        self.render_section_png(scene, view, None, width, height)
    }

    /// Cut open at the section, if there is one.
    pub fn render_section_png(
        &self,
        scene: &[SceneBody],
        view: &ViewSpec,
        section: Option<Section>,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, RenderError> {
        check_size(width, height)?;
        let mut viewport = Viewport::default();
        viewport.resize(width.into(), height.into(), 1.0);
        viewport.set_scene(scene.to_vec())?;
        viewport.set_section(section)?;
        viewport.set_view(view)?;
        self.render_viewport(&viewport)
    }

    /// Draws the whole view of a flat scene with a small margin.
    pub fn render_flat_png(&self, scene: &FlatScene, width: u32, height: u32) -> Result<Vec<u8>, RenderError> {
        check_size(width, height)?;
        let mut viewport = FlatViewport::default();
        viewport.resize(width.into(), height.into(), 1.0);
        viewport.update(scene.update_for(&viewport.marks()))?;
        self.render_flat_viewport(&viewport)
    }

    /// Draws a viewport at its own size, highlights included, as a PNG.
    pub fn render_viewport(&self, viewport: &Viewport) -> Result<Vec<u8>, RenderError> {
        self.render(viewport, |painters| &mut painters.bodies)
    }

    /// Draws a viewport at its own size, highlights included, as a PNG.
    pub fn render_flat_viewport(&self, viewport: &FlatViewport) -> Result<Vec<u8>, RenderError> {
        self.render(viewport, |painters| &mut painters.flat)
    }

    fn render<V: Drawable>(&self, view: &V, painter: PainterOf<V>) -> Result<Vec<u8>, RenderError> {
        let (width, height) = view.pixel_size();
        check_size(width, height)?;
        let start = Instant::now();
        let mut studio = self.studio.lock().unwrap_or_else(PoisonError::into_inner);
        let mut result = studio.photograph(view, painter);
        if result.is_err() || studio.gpu.loss.is_raised() {
            tracing::warn!(error = ?result.as_ref().err(), "the graphics device failed, opening a new one");
            *studio = Studio::open(self.adapters)?;
            result = studio.photograph(view, painter);
        }
        let png = encode_png(&result?, width, height)?;
        tracing::debug!(width, height, duration = ?start.elapsed(), "picture rendered");
        Ok(png)
    }
}

fn check_size(width: u32, height: u32) -> Result<(), RenderError> {
    let allowed = 1..=MAX_IMAGE_SIZE;
    if allowed.contains(&width) && allowed.contains(&height) {
        Ok(())
    } else {
        Err(RenderError::BadSize { width, height })
    }
}

impl Studio {
    fn open(adapters: &[Adapter]) -> Result<Self, RenderError> {
        let instance = Instance::new(InstanceDescriptor {
            backends: Backends::DX12 | Backends::VULKAN,
            ..InstanceDescriptor::new_without_display_handle()
        });
        let mut reason = "none was tried".to_owned();
        for adapter in adapters {
            match pollster::block_on(open_gpu(&instance, *adapter)) {
                Ok(gpu) => return Ok(Self { gpu, painters: Painters::default() }),
                Err(error) => reason = format!("{adapter:?}: {error}"),
            }
        }
        Err(RenderError::Unavailable(reason))
    }

    fn photograph<V: Drawable>(&mut self, view: &V, painter: PainterOf<V>) -> Result<Vec<u8>, RenderError> {
        let (width, height) = view.pixel_size();
        let texture = target_texture(&self.gpu, FORMAT, width, height);
        let painter = painter(&mut self.painters).get_or_insert_with(|| V::new_painter(&self.gpu, FORMAT));
        view.paint(painter, &self.gpu, (width, height), &texture.create_view(&Default::default()));
        let pixels = read_pixels(&self.gpu, &texture);
        self.gpu.take_error()?;
        pixels
    }
}

async fn open_gpu(instance: &Instance, adapter: Adapter) -> Result<Gpu, RenderError> {
    let options = RequestAdapterOptions {
        power_preference: PowerPreference::HighPerformance,
        force_fallback_adapter: adapter == Adapter::Software,
        ..Default::default()
    };
    let adapter =
        instance.request_adapter(&options).await.map_err(|error| RenderError::Unavailable(error.to_string()))?;
    Gpu::open(&adapter, Limits::default()).await
}

#[cfg(test)]
mod tests;
