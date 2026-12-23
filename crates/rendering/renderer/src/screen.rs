use std::{future::poll_fn, sync::Arc, task::Poll};

use wgpu::{
    Backends, CurrentSurfaceTexture, Instance, InstanceDescriptor, Limits, RequestAdapterOptions, Surface,
    SurfaceConfiguration, SurfaceTarget, web_sys::HtmlCanvasElement,
};

use crate::{
    RenderError, Viewport,
    gpu::{Gpu, Painter},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    WebGpu,
    WebGl2,
}

/// Why a screen stopped drawing.
#[derive(Debug)]
pub enum Trouble {
    /// The device is gone. Only a new screen can draw.
    Lost(String),
    Failed(RenderError),
}

/// Draws viewports into a canvas.
pub struct Screen {
    backend: Backend,
    surface: Surface<'static>,
    config: SurfaceConfiguration,
    gpu: Gpu,
    painter: Painter,
}

impl Screen {
    pub async fn open(canvas: &HtmlCanvasElement) -> Result<Self, RenderError> {
        let webgpu_error = match Self::open_with(canvas, Backend::WebGpu).await {
            Ok(screen) => return Ok(screen),
            Err(error) => error,
        };
        Self::open_with(canvas, Backend::WebGl2)
            .await
            .map_err(|error| RenderError::Unavailable(format!("WebGPU: {webgpu_error}; WebGL2: {error}")))
    }

    async fn open_with(canvas: &HtmlCanvasElement, backend: Backend) -> Result<Self, RenderError> {
        let unavailable = |error: &dyn std::fmt::Display| RenderError::Unavailable(error.to_string());
        let (backends, limits) = match backend {
            Backend::WebGpu => (Backends::BROWSER_WEBGPU, Limits::default()),
            Backend::WebGl2 => (Backends::GL, Limits::downlevel_webgl2_defaults()),
        };
        let instance =
            Instance::new(InstanceDescriptor { backends, ..InstanceDescriptor::new_without_display_handle() });
        let create_surface =
            || instance.create_surface(SurfaceTarget::Canvas(canvas.clone())).map_err(|error| unavailable(&error));

        // A canvas serves only the first kind of context it was asked for. WebGPU can prove that it
        // works before asking, which leaves the canvas free for WebGL2; WebGL2 needs the canvas first.
        let early_surface = if backend == Backend::WebGl2 { Some(create_surface()?) } else { None };
        let options = RequestAdapterOptions { compatible_surface: early_surface.as_ref(), ..Default::default() };
        let adapter = instance.request_adapter(&options).await.map_err(|error| unavailable(&error))?;
        let gpu = Gpu::open(&adapter, limits).await?;
        let surface = early_surface.map_or_else(create_surface, Ok)?;

        // The shaders write sRGB values themselves, so the canvas must not convert them again.
        let config = surface
            .get_default_config(&adapter, 1, 1)
            .map(|config| SurfaceConfiguration { format: config.format.remove_srgb_suffix(), ..config })
            .ok_or_else(|| RenderError::Unavailable("the canvas has no usable format".to_owned()))?;
        surface.configure(&gpu.device, &config);
        let painter = Painter::new(&gpu, config.format);
        gpu.take_error()?;
        Ok(Self { backend, surface, config, gpu, painter })
    }

    pub fn backend(&self) -> Backend {
        self.backend
    }

    /// Names the graphics hardware, for logs.
    pub fn adapter(&self) -> String {
        let info = self.gpu.device.adapter_info();
        format!("{:?}, {} {}", self.backend, info.name, info.driver).trim_end().to_owned()
    }

    /// Draws one frame. Does nothing once the device is lost. WebGPU reports an error only later, as `trouble`.
    pub fn draw(&mut self, viewport: &Viewport) -> Result<(), RenderError> {
        if self.gpu.loss.is_raised() {
            return Ok(());
        }
        let limit = self.gpu.device.limits().max_texture_dimension_2d;
        let (width, height) = viewport.pixel_size();
        let size = (width.min(limit), height.min(limit));
        if (self.config.width, self.config.height) != size {
            (self.config.width, self.config.height) = size;
            self.surface.configure(&self.gpu.device, &self.config);
        }
        match self.surface.get_current_texture() {
            CurrentSurfaceTexture::Success(frame) | CurrentSurfaceTexture::Suboptimal(frame) => {
                let view = frame.texture.create_view(&Default::default());
                self.painter.paint(&self.gpu, &viewport.picture(size), &view);
                self.gpu.queue.present(frame);
            }
            CurrentSurfaceTexture::Outdated | CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.gpu.device, &self.config);
            }
            CurrentSurfaceTexture::Timeout | CurrentSurfaceTexture::Occluded | CurrentSurfaceTexture::Validation => {}
        }
        let result = self.gpu.take_error();
        // The frame that finds out about the loss fails, too, and `trouble` already tells why.
        if self.gpu.loss.is_raised() { Ok(()) } else { result }
    }

    /// Resolves when the device is lost, or reports an error that no frame has returned.
    pub fn trouble(&self) -> impl Future<Output = Trouble> + use<> {
        let (loss, error) = (Arc::clone(&self.gpu.loss), Arc::clone(&self.gpu.error));
        poll_fn(move |context| match loss.poll_raised(context) {
            Poll::Ready(reason) => Poll::Ready(Trouble::Lost(reason)),
            Poll::Pending => error.poll_raised(context).map(|message| Trouble::Failed(RenderError::Failed(message))),
        })
    }

    /// Lets the host report a loss that only the canvas is told about.
    pub fn loss_reporter(&self) -> impl Fn(String) + use<> {
        let loss = Arc::clone(&self.gpu.loss);
        move |reason| loss.raise(reason)
    }
}
