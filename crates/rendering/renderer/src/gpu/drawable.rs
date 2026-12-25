use wgpu::{TextureFormat, TextureView};

use super::Gpu;

/// A view that can be drawn. It names its own painter, so that a device compiles no shaders for views it never shows.
pub trait Drawable: 'static {
    /// Keeps what it has uploaded for the next frame.
    type Painter;

    fn new_painter(gpu: &Gpu, format: TextureFormat) -> Self::Painter;

    /// Width and height in device pixels.
    fn pixel_size(&self) -> (u32, u32);

    /// Submits one frame of `size` device pixels, which is less than `pixel_size` where the device has a limit.
    fn paint(&self, painter: &mut Self::Painter, gpu: &Gpu, size: (u32, u32), into: &TextureView);
}
