use std::collections::HashMap;

use bytemuck::{bytes_of, cast_slice};
use wgpu::{
    BindGroup, Buffer, BufferUsages, Color, CommandEncoderDescriptor, IndexFormat, LoadOp, Operations, RenderPass,
    RenderPassColorAttachment, RenderPassDepthStencilAttachment, RenderPassDescriptor, StoreOp, TextureFormat,
    TextureView,
};

use super::{
    Gpu,
    body_buffers::BodyBuffers,
    pipelines::Pipelines,
    targets::Targets,
    triad::{self, MAX_STROKES, Stroke},
    uniforms::{FrameUniform, StyleUniform},
};
use crate::{
    camera::Lens,
    pick::{Pick, PickKind},
    scene::Scene,
    theme,
    viewport::Highlight,
};

/// Draws a scene into a texture view.
pub(crate) struct Painter {
    format: TextureFormat,
    pipelines: Pipelines,
    styles: Styles,
    frame_buffer: Buffer,
    frame: BindGroup,
    triad: Buffer,
    bodies: HashMap<String, BodyBuffers>,
    targets: Option<Targets>,
}

struct Styles {
    edge: BindGroup,
    hover_face: BindGroup,
    hover_edge: BindGroup,
    selected_face: BindGroup,
    selected_edge: BindGroup,
}

/// Everything that decides how a frame looks.
pub(crate) struct Picture<'a> {
    pub scene: &'a Scene,
    pub lens: Lens,
    pub highlight: &'a Highlight,
    /// Device pixels.
    pub width: u32,
    pub height: u32,
}

impl Painter {
    pub fn new(gpu: &Gpu, format: TextureFormat) -> Self {
        let pipelines = Pipelines::new(&gpu.device, format);
        let style = |label, style: StyleUniform| pipelines.uniform(gpu, label, &style);
        let styles = Styles {
            edge: style("edge style", (&theme::EDGE).into()),
            hover_face: style("hovered face style", theme::HOVER_FACE.into()),
            hover_edge: style("hovered edge style", (&theme::HOVER_EDGE).into()),
            selected_face: style("selected face style", theme::SELECTED_FACE.into()),
            selected_edge: style("selected edge style", (&theme::SELECTED_EDGE).into()),
        };
        let (frame_buffer, frame) =
            pipelines.uniform_buffer(gpu, "frame", &<FrameUniform as bytemuck::Zeroable>::zeroed());
        let triad = gpu.buffer("triad", &[0; MAX_STROKES * size_of::<Stroke>()], BufferUsages::VERTEX);
        Self { format, pipelines, styles, frame_buffer, frame, triad, bodies: HashMap::new(), targets: None }
    }

    /// Uploads what changed and submits one frame.
    pub fn paint(&mut self, gpu: &Gpu, picture: &Picture, into: &TextureView) {
        let Picture { lens, width, height, .. } = *picture;
        self.upload_changes(gpu, picture.scene);
        gpu.queue.write_buffer(&self.frame_buffer, 0, bytes_of(&FrameUniform::new(&lens, width, height)));
        let strokes = triad::strokes(&lens.view, height.into(), f64::from(height) / lens.size.height);
        gpu.queue.write_buffer(&self.triad, 0, cast_slice(&strokes));

        if self.targets.as_ref().is_none_or(|targets| (targets.width, targets.height) != (width, height)) {
            self.targets = Some(Targets::new(&gpu.device, self.format, width, height));
        }
        let Some(targets) = &self.targets else { return };
        let mut encoder = gpu.device.create_command_encoder(&CommandEncoderDescriptor { label: Some("frame") });
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("frame"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: &targets.color,
                depth_slice: None,
                resolve_target: Some(into),
                ops: Operations { load: LoadOp::Clear(Color::WHITE), store: StoreOp::Discard },
            })],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: &targets.depth,
                depth_ops: Some(Operations { load: LoadOp::Clear(0.0), store: StoreOp::Discard }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        self.draw(&mut pass, picture, strokes.len() as u32);
        drop(pass);
        gpu.queue.submit([encoder.finish()]);
    }

    fn upload_changes(&mut self, gpu: &Gpu, scene: &Scene) {
        self.bodies.retain(|id, buffers| scene.get(id).is_some_and(|body| body.revision == buffers.revision));
        for (id, body) in scene.iter() {
            if !self.bodies.contains_key(id) {
                self.bodies.insert(id.to_owned(), BodyBuffers::new(gpu, &self.pipelines, body));
            }
        }
    }

    fn draw(&self, pass: &mut RenderPass, picture: &Picture, stroke_count: u32) {
        pass.set_bind_group(0, &self.frame, &[]);
        pass.set_pipeline(&self.pipelines.background);
        pass.draw(0..3, 0..1);

        self.draw_faces(pass, picture);

        pass.set_pipeline(&self.pipelines.face_tint);
        self.draw_highlights(
            pass,
            picture.highlight,
            PickKind::Face,
            &self.styles.selected_face,
            &self.styles.hover_face,
        );

        pass.set_pipeline(&self.pipelines.edges);
        pass.set_bind_group(2, &self.styles.edge, &[]);
        for buffers in self.bodies.values().filter(|buffers| buffers.segment_count() > 0) {
            pass.set_bind_group(1, &buffers.uniform, &[]);
            pass.set_vertex_buffer(0, buffers.segments.slice(..));
            pass.draw(0..4, 0..buffers.segment_count());
        }
        self.draw_highlights(
            pass,
            picture.highlight,
            PickKind::Edge,
            &self.styles.selected_edge,
            &self.styles.hover_edge,
        );

        pass.set_pipeline(&self.pipelines.triad);
        pass.set_vertex_buffer(0, self.triad.slice(..));
        pass.draw(0..4, 0..stroke_count);
    }

    /// Solid bodies first, then translucent ones from back to front.
    fn draw_faces(&self, pass: &mut RenderPass, picture: &Picture) {
        let mut translucent = Vec::new();
        pass.set_pipeline(&self.pipelines.opaque_faces);
        for (id, body) in picture.scene.iter() {
            let Some(buffers) = self.bodies.get(id) else { continue };
            if body.color[3] < 1.0 {
                let depth: f64 =
                    body.corners().iter().map(|corner| -picture.lens.view.transform_point3(*corner).z).sum();
                translucent.push((depth, buffers));
                continue;
            }
            bind_mesh(pass, buffers);
            pass.draw_indexed(0..buffers.index_count, 0, 0..1);
        }
        if translucent.is_empty() {
            return;
        }
        translucent.sort_by(|(a, _), (b, _)| b.total_cmp(a));
        pass.set_pipeline(&self.pipelines.translucent_faces);
        for (_, buffers) in translucent {
            bind_mesh(pass, buffers);
            pass.draw_indexed(0..buffers.index_count, 0, 0..1);
        }
    }

    /// Hover comes last so it shows on a selected shape too.
    fn draw_highlights(
        &self,
        pass: &mut RenderPass,
        highlight: &Highlight,
        kind: PickKind,
        selected: &BindGroup,
        hover: &BindGroup,
    ) {
        for (picks, style) in [(&highlight.selected[..], selected), (highlight.hover.as_slice(), hover)] {
            pass.set_bind_group(2, style, &[]);
            for pick in picks.iter().filter(|pick| pick.kind == kind) {
                self.draw_pick(pass, pick);
            }
        }
    }

    fn draw_pick(&self, pass: &mut RenderPass, pick: &Pick) {
        let Some(buffers) = self.bodies.get(&pick.body) else { return };
        let ranges = match pick.kind {
            PickKind::Face => &buffers.faces,
            PickKind::Edge => &buffers.edges,
        };
        let Some(range) = ranges.get(pick.index as usize).filter(|range| !range.is_empty()).cloned() else { return };
        match pick.kind {
            PickKind::Face => {
                bind_mesh(pass, buffers);
                pass.draw_indexed(range, 0, 0..1);
            }
            PickKind::Edge => {
                // WebGL2 cannot start at a later instance, so the buffer is bound at an offset instead.
                let stride = size_of::<[f32; 6]>() as u64;
                pass.set_bind_group(1, &buffers.uniform, &[]);
                pass.set_vertex_buffer(0, buffers.segments.slice(u64::from(range.start) * stride..));
                pass.draw(0..4, 0..range.len() as u32);
            }
        }
    }
}

fn bind_mesh(pass: &mut RenderPass, buffers: &BodyBuffers) {
    pass.set_bind_group(1, &buffers.uniform, &[]);
    pass.set_vertex_buffer(0, buffers.positions.slice(..));
    pass.set_vertex_buffer(1, buffers.normals.slice(..));
    pass.set_index_buffer(buffers.indices.slice(..), IndexFormat::Uint32);
}
