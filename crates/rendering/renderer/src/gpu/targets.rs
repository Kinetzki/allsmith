use wgpu::{
    Color, CommandEncoder, Device, Extent3d, LoadOp, Operations, RenderPass, RenderPassColorAttachment,
    RenderPassDepthStencilAttachment, RenderPassDescriptor, StoreOp, TextureDescriptor, TextureDimension,
    TextureFormat, TextureUsages, TextureView,
};

pub(super) const SAMPLES: u32 = 4;
pub(super) const DEPTH_FORMAT: TextureFormat = TextureFormat::Depth32Float;

/// What a painter draws on before the picture is resolved into the visible one.
pub(super) struct Targets {
    format: TextureFormat,
    has_depth: bool,
    /// Those of the last frame.
    textures: Option<Textures>,
}

struct Textures {
    size: (u32, u32),
    color: TextureView,
    depth: Option<TextureView>,
}

impl Targets {
    /// The depth is only for painters whose pipelines use it.
    pub fn new(format: TextureFormat, has_depth: bool) -> Self {
        Self { format, has_depth, textures: None }
    }

    /// Starts a frame of `size` device pixels on a plain background.
    pub fn begin<'a>(
        &mut self,
        device: &Device,
        encoder: &'a mut CommandEncoder,
        size: (u32, u32),
        background: Color,
        into: &TextureView,
    ) -> RenderPass<'a> {
        self.textures.take_if(|textures| textures.size != size);
        let textures = self.textures.get_or_insert_with(|| Textures::new(device, self.format, self.has_depth, size));
        encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("frame"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: &textures.color,
                depth_slice: None,
                resolve_target: Some(into),
                ops: Operations { load: LoadOp::Clear(background), store: StoreOp::Discard },
            })],
            depth_stencil_attachment: textures.depth.as_ref().map(|view| RenderPassDepthStencilAttachment {
                view,
                depth_ops: Some(Operations { load: LoadOp::Clear(0.0), store: StoreOp::Discard }),
                stencil_ops: None,
            }),
            ..Default::default()
        })
    }
}

impl Textures {
    fn new(device: &Device, format: TextureFormat, has_depth: bool, size: (u32, u32)) -> Self {
        let view = |label, format| {
            let texture = device.create_texture(&TextureDescriptor {
                label: Some(label),
                size: Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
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
        Self { size, color: view("color", format), depth: has_depth.then(|| view("depth", DEPTH_FORMAT)) }
    }
}

impl Drop for Textures {
    /// Every step of a changing window size needs new ones, and a browser does not free them in time by itself.
    fn drop(&mut self) {
        self.color.texture().destroy();
        if let Some(depth) = &self.depth {
            depth.texture().destroy();
        }
    }
}
