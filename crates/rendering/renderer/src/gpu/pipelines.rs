use bytemuck::{Pod, bytes_of};
use wgpu::{
    BindGroup, BindGroupDescriptor, BindGroupEntry, BindGroupLayout, BindGroupLayoutDescriptor, BindGroupLayoutEntry,
    BindingType, BlendState, Buffer, BufferBindingType, BufferUsages, ColorTargetState, ColorWrites, CompareFunction,
    DepthBiasState, DepthStencilState, Device, FragmentState, MultisampleState, PipelineLayoutDescriptor,
    PrimitiveState, PrimitiveTopology, RenderPipeline, RenderPipelineDescriptor, ShaderModuleDescriptor, ShaderSource,
    ShaderStages, TextureFormat, VertexBufferLayout, VertexState, VertexStepMode, vertex_attr_array,
};

use super::{
    Gpu,
    targets::{DEPTH_FORMAT, SAMPLES},
    triad::Stroke,
};

const SHADERS: &str = concat!(
    include_str!("shaders/frame.wgsl"),
    include_str!("shaders/background.wgsl"),
    include_str!("shaders/faces.wgsl"),
    include_str!("shaders/edges.wgsl"),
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
    uniform_layout: BindGroupLayout,
    pub background: RenderPipeline,
    pub opaque_faces: RenderPipeline,
    pub translucent_faces: RenderPipeline,
    pub face_tint: RenderPipeline,
    pub edges: RenderPipeline,
    pub triad: RenderPipeline,
}

struct Recipe<'a> {
    vertex: &'a str,
    fragment: &'a str,
    buffers: &'a [Option<VertexBufferLayout<'a>>],
    topology: PrimitiveTopology,
    /// How many of the groups frame, body and style the shader reads.
    uniforms: usize,
    depth_write: bool,
    depth_compare: CompareFunction,
    depth_bias: DepthBiasState,
    blend: Option<BlendState>,
}

impl Pipelines {
    pub fn new(device: &Device, format: TextureFormat) -> Self {
        let uniform_layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("uniform"),
            entries: &[BindGroupLayoutEntry {
                binding: 0,
                visibility: ShaderStages::VERTEX_FRAGMENT,
                ty: BindingType::Buffer {
                    ty: BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let shaders = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("allsmith"),
            source: ShaderSource::Wgsl(SHADERS.into()),
        });
        let build = |recipe: Recipe| {
            let layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
                label: Some(recipe.fragment),
                bind_group_layouts: &vec![Some(&uniform_layout); recipe.uniforms],
                immediate_size: 0,
            });
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(recipe.fragment),
                layout: Some(&layout),
                vertex: VertexState {
                    module: &shaders,
                    entry_point: Some(recipe.vertex),
                    compilation_options: Default::default(),
                    buffers: recipe.buffers,
                },
                primitive: PrimitiveState { topology: recipe.topology, ..Default::default() },
                depth_stencil: Some(DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(recipe.depth_write),
                    depth_compare: Some(recipe.depth_compare),
                    stencil: Default::default(),
                    bias: recipe.depth_bias,
                }),
                multisample: MultisampleState { count: SAMPLES, ..Default::default() },
                fragment: Some(FragmentState {
                    module: &shaders,
                    entry_point: Some(recipe.fragment),
                    compilation_options: Default::default(),
                    targets: &[Some(ColorTargetState { format, blend: recipe.blend, write_mask: ColorWrites::ALL })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let faces = || Recipe {
            vertex: "surface",
            fragment: "shaded",
            buffers: MESH_VERTEX,
            topology: PrimitiveTopology::TriangleList,
            uniforms: 2,
            depth_write: true,
            depth_compare: CompareFunction::GreaterEqual,
            depth_bias: BEHIND_LINES,
            blend: None,
        };
        let screen = |vertex, fragment, buffers| Recipe {
            vertex,
            fragment,
            buffers,
            uniforms: 1,
            depth_write: false,
            depth_compare: CompareFunction::Always,
            depth_bias: Default::default(),
            ..faces()
        };
        let strip = PrimitiveTopology::TriangleStrip;
        let blend = Some(BlendState::ALPHA_BLENDING);
        Self {
            background: build(screen("gradient", "backdrop", &[])),
            opaque_faces: build(faces()),
            translucent_faces: build(Recipe { depth_write: false, blend, ..faces() }),
            face_tint: build(Recipe { fragment: "tinted", uniforms: 3, depth_write: false, blend, ..faces() }),
            edges: build(Recipe {
                vertex: "edge",
                fragment: "colored",
                buffers: EDGE_SEGMENT,
                topology: strip,
                uniforms: 3,
                depth_bias: Default::default(),
                ..faces()
            }),
            triad: build(Recipe { topology: strip, blend, ..screen("stroke", "rounded", TRIAD_STROKE) }),
            uniform_layout,
        }
    }

    pub fn uniform(&self, gpu: &Gpu, label: &str, value: &impl Pod) -> BindGroup {
        self.uniform_buffer(gpu, label, value).1
    }

    /// A uniform that can be written again.
    pub fn uniform_buffer(&self, gpu: &Gpu, label: &str, value: &impl Pod) -> (Buffer, BindGroup) {
        let buffer = gpu.buffer(label, bytes_of(value), BufferUsages::UNIFORM);
        let group = gpu.device.create_bind_group(&BindGroupDescriptor {
            label: Some(label),
            layout: &self.uniform_layout,
            entries: &[BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() }],
        });
        (buffer, group)
    }
}
