use wgpu::{Device, Extent3d, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureView};

pub(super) const SAMPLES: u32 = 4;
pub(super) const DEPTH_FORMAT: TextureFormat = TextureFormat::Depth32Float;

/// The multisampled picture and its depth, which are resolved into the visible one.
pub(super) struct Targets {
    pub color: TextureView,
    pub depth: TextureView,
    pub width: u32,
    pub height: u32,
}

impl Targets {
    pub fn new(device: &Device, format: TextureFormat, width: u32, height: u32) -> Self {
        let view = |label, format| {
            let texture = device.create_texture(&TextureDescriptor {
                label: Some(label),
                size: Extent3d { width, height, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: SAMPLES,
                dimension: TextureDimension::D2,
                format,
                usage: TextureUsages::RENDER_ATTACHMENT,
                texture_binding_view_dimension: None,
                view_formats: &[],
            });
            texture.create_view(&Default::default())
        };
        Self { color: view("color", format), depth: view("depth", DEPTH_FORMAT), width, height }
    }
}

impl Drop for Targets {
    /// Every step of a changing window size needs new ones, and a browser does not free them in time by itself.
    fn drop(&mut self) {
        self.color.texture().destroy();
        self.depth.texture().destroy();
    }
}
