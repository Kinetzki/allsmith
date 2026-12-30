use bytemuck::cast_slice;
use wgpu::{
    BindGroup, BlendComponent, BlendFactor, BlendOperation, BlendState, Buffer, BufferUsages, ColorWrites, RenderPass,
    RenderPipeline, TextureFormat,
};

use super::{
    Gpu,
    pipelines::{blended_faces, edges, faces, screen, shaders},
    recipe::{Recipe, UniformLayout},
    uniforms::{BodyUniform, StyleUniform},
};
use crate::{
    scene::{Body, Scene},
    spatial::{Plane, Rest},
    theme,
};

/// Leaves alone what has an alpha of 0, which is where a solid body is cut.
const BESIDE_CUTS: BlendState = BlendState {
    color: BlendComponent {
        src_factor: BlendFactor::DstAlpha,
        dst_factor: BlendFactor::OneMinusDstAlpha,
        operation: BlendOperation::Add,
    },
    alpha: BlendComponent::REPLACE,
};

/// Draws what a section leaves of the bodies that it goes through. A body is closed, so wherever its inside is seen,
/// it is seen through the cut, and drawn as the face of the cut.
pub(super) struct Cutter {
    pub outsides: RenderPipeline,
    pub insides: RenderPipeline,
    pub glass_outsides: RenderPipeline,
    pub glass_insides: RenderPipeline,
    pub outside_tint: RenderPipeline,
    pub inside_tint: RenderPipeline,
    /// Those of all bodies. The ones behind a cut do not shine through it.
    pub edges: RenderPipeline,
    /// Makes the picture opaque again where bodies are cut.
    pub seal: RenderPipeline,
    pub outline: Outline,
    /// Belongs to what is given in the coordinates of the world.
    pub world: BindGroup,
    pub outline_style: BindGroup,
}

impl Cutter {
    pub fn new(gpu: &Gpu, format: TextureFormat, uniforms: &UniformLayout) -> Self {
        let shaders = shaders(&gpu.device, uniforms, format);
        let build = |recipe| shaders.pipeline(recipe);
        let inside = "inside";
        let outline_style: StyleUniform = (&theme::CUT).into();
        Self {
            outsides: build(Recipe { fragment: "outer", ..faces() }),
            insides: build(Recipe { vertex: inside, fragment: "cut", ..faces() }),
            glass_outsides: build(Recipe { fragment: "outer", ..blended_faces() }),
            glass_insides: build(Recipe { vertex: inside, fragment: "cut", ..blended_faces() }),
            outside_tint: build(Recipe { fragment: "tinted_outer", uniforms: 3, ..blended_faces() }),
            inside_tint: build(Recipe { vertex: inside, fragment: "tinted_cut", uniforms: 3, ..blended_faces() }),
            edges: build(Recipe { blend: Some(BESIDE_CUTS), writes: ColorWrites::COLOR, ..edges() }),
            seal: build(Recipe { writes: ColorWrites::ALPHA, ..screen("gradient", "backdrop", &[]) }),
            outline: Outline::default(),
            world: uniforms.uniform(gpu, "world", &BodyUniform::WORLD),
            outline_style: uniforms.uniform(gpu, "outline style", &outline_style),
        }
    }
}

/// The lines in which a section meets the bodies.
#[derive(Default)]
pub(super) struct Outline {
    of: Option<(Plane, Vec<u64>)>,
    segments: Option<Buffer>,
    count: u32,
}

impl Outline {
    /// Works the lines out again when the section or one of the bodies that it cuts has changed.
    pub fn upload_changes(&mut self, gpu: &Gpu, section: Plane, scene: &Scene) {
        let is_cut = |body: &&Body| body.rest(Some(section)) == Rest::Cut;
        let bodies: Vec<&Body> = scene.iter().map(|(_, body)| body).filter(is_cut).collect();
        let of = Some((section, bodies.iter().map(|body| body.revision).collect()));
        if self.of == of {
            return;
        }
        let segments: Vec<[f32; 6]> = bodies.iter().flat_map(|body| body.outline(section)).collect();
        self.free();
        self.count = segments.len() as u32;
        self.segments = Some(gpu.buffer("outline", cast_slice(&segments), BufferUsages::VERTEX));
        self.of = of;
    }

    pub fn draw(&self, pass: &mut RenderPass) {
        if let Some(segments) = self.segments.as_ref().filter(|_| self.count > 0) {
            pass.set_vertex_buffer(0, segments.slice(..));
            pass.draw(0..4, 0..self.count);
        }
    }

    /// A browser does not free the buffers of older outlines in time by itself.
    fn free(&mut self) {
        if let Some(segments) = self.segments.take() {
            segments.destroy();
        }
    }
}

impl Drop for Outline {
    fn drop(&mut self) {
        self.free();
    }
}
