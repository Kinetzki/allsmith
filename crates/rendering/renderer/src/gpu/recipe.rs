//! Makes the pipelines and uniforms of every painter.

use bytemuck::{Pod, bytes_of};
use wgpu::{
    BindGroup, BindGroupDescriptor, BindGroupEntry, BindGroupLayout, BindGroupLayoutDescriptor, BindGroupLayoutEntry,
    BindingType, BlendState, Buffer, BufferBindingType, BufferUsages, ColorTargetState, ColorWrites, DepthStencilState,
    Device, Face, FragmentState, MultisampleState, PipelineLayoutDescriptor, PrimitiveState, PrimitiveTopology,
    RenderPipeline, RenderPipelineDescriptor, ShaderModule, ShaderModuleDescriptor, ShaderSource, ShaderStages,
    TextureFormat, VertexBufferLayout, VertexState,
};

use super::{Gpu, targets::SAMPLES};

/// How shapes of one kind are drawn.
pub(super) struct Recipe<'a> {
    pub vertex: &'a str,
    pub fragment: &'a str,
    pub buffers: &'a [Option<VertexBufferLayout<'a>>],
    pub topology: PrimitiveTopology,
    /// Triangles that are seen from this side are left out.
    pub hidden_side: Option<Face>,
    /// How many uniforms the shader reads, counted from the first group.
    pub uniforms: usize,
    pub depth: Option<DepthStencilState>,
    pub blend: Option<BlendState>,
    pub writes: ColorWrites,
}

/// The shaders of one painter.
pub(super) struct Shaders<'a> {
    device: &'a Device,
    module: ShaderModule,
    uniforms: &'a UniformLayout,
    format: TextureFormat,
}

impl<'a> Shaders<'a> {
    pub fn new(device: &'a Device, source: &str, uniforms: &'a UniformLayout, format: TextureFormat) -> Self {
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("allsmith"),
            source: ShaderSource::Wgsl(source.into()),
        });
        Self { device, module, uniforms, format }
    }

    pub fn pipeline(&self, recipe: Recipe) -> RenderPipeline {
        let layout = self.device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some(recipe.fragment),
            bind_group_layouts: &vec![Some(&self.uniforms.0); recipe.uniforms],
            immediate_size: 0,
        });
        self.device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some(recipe.fragment),
            layout: Some(&layout),
            vertex: VertexState {
                module: &self.module,
                entry_point: Some(recipe.vertex),
                compilation_options: Default::default(),
                buffers: recipe.buffers,
            },
            primitive: PrimitiveState {
                topology: recipe.topology,
                cull_mode: recipe.hidden_side,
                ..Default::default()
            },
            depth_stencil: recipe.depth,
            multisample: MultisampleState { count: SAMPLES, ..Default::default() },
            fragment: Some(FragmentState {
                module: &self.module,
                entry_point: Some(recipe.fragment),
                compilation_options: Default::default(),
                targets: &[Some(ColorTargetState {
                    format: self.format,
                    blend: recipe.blend,
                    write_mask: recipe.writes,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
    }
}

/// The layout of a bind group that holds a single uniform.
pub(super) struct UniformLayout(BindGroupLayout);

impl UniformLayout {
    pub fn new(device: &Device) -> Self {
        Self(device.create_bind_group_layout(&BindGroupLayoutDescriptor {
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
        }))
    }

    pub fn uniform(&self, gpu: &Gpu, label: &str, value: &impl Pod) -> BindGroup {
        self.uniform_buffer(gpu, label, value).1
    }

    /// A uniform that can be written again.
    pub fn uniform_buffer(&self, gpu: &Gpu, label: &str, value: &impl Pod) -> (Buffer, BindGroup) {
        let buffer = gpu.buffer(label, bytes_of(value), BufferUsages::UNIFORM);
        let group = gpu.device.create_bind_group(&BindGroupDescriptor {
            label: Some(label),
            layout: &self.0,
            entries: &[BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() }],
        });
        (buffer, group)
    }
}
