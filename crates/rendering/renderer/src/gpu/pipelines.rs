use wgpu::{
    BlendState, ColorWrites, CompareFunction, DepthBiasState, DepthStencilState, Device, Face, PrimitiveTopology,
    RenderPipeline, TextureFormat, VertexBufferLayout, VertexStepMode, vertex_attr_array,
};

use super::{
    recipe::{Recipe, Shaders, UniformLayout},
    targets::DEPTH_FORMAT,
    triad::Stroke,
};

const SHADERS: &str = concat!(
    include_str!("shaders/frame.wgsl"),
    include_str!("shaders/background.wgsl"),
    include_str!("shaders/faces.wgsl"),
    include_str!("shaders/edges.wgsl"),
    include_str!("shaders/stroke.wgsl"),
    include_str!("shaders/triad.wgsl"),
);

/// An edge line has one depth across its width, so a surface that rises beside it would cover half of it.
/// This pushes surfaces back by what they rise over 0.6 pixels. More would let lines show through thin walls
/// that are seen at an angle.
const BEHIND_LINES: DepthBiasState = DepthBiasState { constant: 0, slope_scale: -0.6, clamp: 0.0 };

const POINT_SIZE: u64 = size_of::<[f32; 3]>() as u64;
const MESH_VERTEX: &[Option<VertexBufferLayout>] = &[
    Some(VertexBufferLayout {
        array_stride: POINT_SIZE,
        step_mode: VertexStepMode::Vertex,
        attributes: &vertex_attr_array![0 => Float32x3],
    }),
    Some(VertexBufferLayout {
        array_stride: POINT_SIZE,
        step_mode: VertexStepMode::Vertex,
        attributes: &vertex_attr_array![1 => Float32x3],
    }),
    Some(VertexBufferLayout {
        array_stride: size_of::<[u8; 4]>() as u64,
        step_mode: VertexStepMode::Vertex,
        attributes: &vertex_attr_array![2 => Unorm8x4],
    }),
];
const EDGE_SEGMENT: &[Option<VertexBufferLayout>] = &[Some(VertexBufferLayout {
    array_stride: 2 * POINT_SIZE,
    step_mode: VertexStepMode::Instance,
    attributes: &vertex_attr_array![0 => Float32x3, 1 => Float32x3],
})];
const TRIAD_STROKE: &[Option<VertexBufferLayout>] = &[Some(VertexBufferLayout {
    array_stride: size_of::<Stroke>() as u64,
    step_mode: VertexStepMode::Instance,
    attributes: &vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x4, 3 => Float32],
})];

pub(super) struct Pipelines {
    pub uniforms: UniformLayout,
    pub background: RenderPipeline,
    pub opaque_faces: RenderPipeline,
    /// For triangles that are seen from the front, and for those that are seen from the back.
    pub translucent_fronts: RenderPipeline,
    pub translucent_backs: RenderPipeline,
    pub face_tint: RenderPipeline,
    pub edges: RenderPipeline,
    pub triad: RenderPipeline,
}

impl Pipelines {
    pub fn new(device: &Device, format: TextureFormat) -> Self {
        let uniforms = UniformLayout::new(device);
        let shaders = shaders(device, &uniforms, format);
        let build = |recipe| shaders.pipeline(recipe);
        Self {
            background: build(screen("gradient", "backdrop", &[])),
            opaque_faces: build(faces()),
            translucent_fronts: build(Recipe { hidden_side: Some(Face::Back), ..blended_faces() }),
            translucent_backs: build(Recipe { hidden_side: Some(Face::Front), ..blended_faces() }),
            face_tint: build(Recipe { fragment: "tinted", uniforms: 3, ..blended_faces() }),
            edges: build(edges()),
            triad: build(Recipe {
                topology: PrimitiveTopology::TriangleStrip,
                blend: Some(BlendState::ALPHA_BLENDING),
                ..screen("stroke", "rounded", TRIAD_STROKE)
            }),
            uniforms,
        }
    }
}

pub(super) fn shaders<'a>(device: &'a Device, uniforms: &'a UniformLayout, format: TextureFormat) -> Shaders<'a> {
    Shaders::new(device, SHADERS, uniforms, format)
}

/// The uniforms are frame and body, and style for what has none of its own.
pub(super) fn faces() -> Recipe<'static> {
    Recipe {
        vertex: "surface",
        fragment: "shaded",
        buffers: MESH_VERTEX,
        topology: PrimitiveTopology::TriangleList,
        hidden_side: None,
        uniforms: 2,
        depth: depth(true, CompareFunction::GreaterEqual, BEHIND_LINES),
        blend: None,
        writes: ColorWrites::ALL,
    }
}

/// Faces that let what is behind them show. They leave the alpha of the picture alone.
pub(super) fn blended_faces() -> Recipe<'static> {
    Recipe {
        depth: depth(false, CompareFunction::GreaterEqual, BEHIND_LINES),
        blend: Some(BlendState::ALPHA_BLENDING),
        writes: ColorWrites::COLOR,
        ..faces()
    }
}

pub(super) fn edges() -> Recipe<'static> {
    Recipe {
        vertex: "edge",
        fragment: "colored",
        buffers: EDGE_SEGMENT,
        topology: PrimitiveTopology::TriangleStrip,
        uniforms: 3,
        depth: depth(true, CompareFunction::GreaterEqual, Default::default()),
        ..faces()
    }
}

/// What has its place in the picture and not in the scene.
pub(super) fn screen(
    vertex: &'static str,
    fragment: &'static str,
    buffers: &'static [Option<VertexBufferLayout<'static>>],
) -> Recipe<'static> {
    let depth = depth(false, CompareFunction::Always, Default::default());
    Recipe { vertex, fragment, buffers, uniforms: 1, depth, ..faces() }
}

fn depth(is_written: bool, compare: CompareFunction, bias: DepthBiasState) -> Option<DepthStencilState> {
    Some(DepthStencilState {
        format: DEPTH_FORMAT,
        depth_write_enabled: Some(is_written),
        depth_compare: Some(compare),
        stencil: Default::default(),
        bias,
    })
}
