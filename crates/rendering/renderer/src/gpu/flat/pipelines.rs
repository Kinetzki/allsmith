use wgpu::{
    BlendComponent, BlendFactor, BlendOperation, BlendState, ColorWrites, Device, PrimitiveTopology, RenderPipeline,
    TextureFormat, VertexBufferLayout, VertexStepMode, vertex_attr_array,
};

use crate::{
    flat::GuideStroke,
    gpu::recipe::{Recipe, Shaders, UniformLayout},
};

const SHADERS: &str = concat!(include_str!("../shaders/stroke.wgsl"), include_str!("../shaders/flat.wgsl"));

const STROKE: &[Option<VertexBufferLayout>] = &[Some(VertexBufferLayout {
    array_stride: size_of::<[f32; 5]>() as u64,
    step_mode: VertexStepMode::Instance,
    attributes: &vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32],
})];
const GUIDE: &[Option<VertexBufferLayout>] = &[Some(VertexBufferLayout {
    array_stride: size_of::<GuideStroke>() as u64,
    step_mode: VertexStepMode::Instance,
    attributes: &vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32, 3 => Unorm8x4],
})];
const CORNER: &[Option<VertexBufferLayout>] = &[Some(VertexBufferLayout {
    array_stride: size_of::<[f32; 2]>() as u64,
    step_mode: VertexStepMode::Vertex,
    attributes: &vertex_attr_array![0 => Float32x2],
})];

const LEAST: BlendComponent =
    BlendComponent { src_factor: BlendFactor::One, dst_factor: BlendFactor::One, operation: BlendOperation::Min };

/// Covers as much of the picture as its alpha has lost, and makes it opaque again.
const REFILL: BlendState = BlendState {
    color: BlendComponent {
        src_factor: BlendFactor::OneMinusDstAlpha,
        dst_factor: BlendFactor::DstAlpha,
        operation: BlendOperation::Add,
    },
    alpha: BlendComponent::REPLACE,
};

pub(super) struct Pipelines {
    pub uniforms: UniformLayout,
    pub shapes: ShapePipelines,
    pub veil: RenderPipeline,
    pub grid: RenderPipeline,
    pub masks: ShapePipelines,
    pub tint: RenderPipeline,
    pub guides: RenderPipeline,
}

pub(super) struct ShapePipelines {
    pub surfaces: RenderPipeline,
    pub strokes: RenderPipeline,
}

impl Pipelines {
    pub fn new(device: &Device, format: TextureFormat) -> Self {
        let uniforms = UniformLayout::new(device);
        let shaders = Shaders::new(device, SHADERS, &uniforms, format);
        // The uniforms are frame and style, or frame and grid.
        let recipe = |vertex, fragment, buffers| Recipe {
            vertex,
            fragment,
            buffers,
            topology: PrimitiveTopology::TriangleList,
            hidden_side: None,
            uniforms: 2,
            depth: None,
            blend: Some(BlendState::ALPHA_BLENDING),
            writes: ColorWrites::ALL,
        };
        let surfaces = |fragment| recipe("surface", fragment, CORNER);
        let strip = |recipe| Recipe { topology: PrimitiveTopology::TriangleStrip, ..recipe };
        let strokes = |fragment| strip(recipe("stroke", fragment, STROKE));
        let mask = |recipe| {
            let blend = Some(BlendState { color: LEAST, alpha: LEAST });
            shaders.pipeline(Recipe { blend, writes: ColorWrites::ALPHA, ..recipe })
        };
        Self {
            shapes: ShapePipelines {
                surfaces: shaders.pipeline(surfaces("filled")),
                strokes: shaders.pipeline(strokes("rounded")),
            },
            veil: shaders.pipeline(recipe("everywhere", "filled", &[])),
            grid: shaders.pipeline(recipe("everywhere", "grid_points", &[])),
            masks: ShapePipelines { surfaces: mask(surfaces("filled_mask")), strokes: mask(strokes("rounded_mask")) },
            tint: shaders.pipeline(Recipe { blend: Some(REFILL), ..recipe("everywhere", "tint", &[]) }),
            // They bring their colours along and need no style.
            guides: shaders.pipeline(Recipe { uniforms: 1, ..strip(recipe("guide", "rounded", GUIDE)) }),
            uniforms,
        }
    }
}
