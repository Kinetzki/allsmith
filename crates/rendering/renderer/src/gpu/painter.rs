use std::collections::HashMap;

use allsmith_mesh_data::ShapeKey;
use bytemuck::{bytes_of, cast_slice};
use wgpu::{BindGroup, Buffer, BufferUsages, Color, CommandEncoderDescriptor, RenderPass, TextureFormat, TextureView};

use super::{
    Gpu,
    body_buffers::BodyBuffers,
    mesh_buffers::MeshBuffers,
    pipelines::Pipelines,
    targets::Targets,
    triad::{self, MAX_STROKES, Stroke},
    uniforms::{FrameUniform, StyleUniform},
};
use crate::{
    camera::Lens,
    pick::{Pick, PickKind},
    scene::{Body, Scene},
    theme,
    viewport::Highlight,
};

/// Draws bodies into a texture view.
pub struct Painter {
    pipelines: Pipelines,
    styles: Styles,
    frame_buffer: Buffer,
    frame: BindGroup,
    triad: Buffer,
    meshes: HashMap<ShapeKey, MeshBuffers>,
    bodies: HashMap<String, BodyBuffers>,
    targets: Targets,
}

/// A body of the scene with what is drawn for it.
struct Shown<'a> {
    body: &'a Body,
    own: &'a BodyBuffers,
    mesh: &'a MeshBuffers,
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
        let style = |label, style: StyleUniform| pipelines.uniforms.uniform(gpu, label, &style);
        let styles = Styles {
            edge: style("edge style", (&theme::EDGE).into()),
            hover_face: style("hovered face style", theme::HOVER_FACE.into()),
            hover_edge: style("hovered edge style", (&theme::HOVER_EDGE).into()),
            selected_face: style("selected face style", theme::SELECTED_FACE.into()),
            selected_edge: style("selected edge style", (&theme::SELECTED_EDGE).into()),
        };
        let (frame_buffer, frame) =
            pipelines.uniforms.uniform_buffer(gpu, "frame", &<FrameUniform as bytemuck::Zeroable>::zeroed());
        let triad = gpu.buffer("triad", &[0; MAX_STROKES * size_of::<Stroke>()], BufferUsages::VERTEX);
        let targets = Targets::new(format, true);
        let (meshes, bodies) = (HashMap::new(), HashMap::new());
        Self { pipelines, styles, frame_buffer, frame, triad, meshes, bodies, targets }
    }

    /// Uploads what changed and submits one frame.
    pub(crate) fn paint(&mut self, gpu: &Gpu, picture: &Picture, into: &TextureView) {
        let Picture { lens, width, height, .. } = *picture;
        self.upload_changes(gpu, picture.scene);
        gpu.queue.write_buffer(&self.frame_buffer, 0, bytes_of(&FrameUniform::new(&lens, width, height)));
        let strokes = triad::strokes(&lens.view, height.into(), f64::from(height) / lens.size.height);
        gpu.queue.write_buffer(&self.triad, 0, cast_slice(&strokes));

        let mut encoder = gpu.device.create_command_encoder(&CommandEncoderDescriptor { label: Some("frame") });
        let mut pass = self.targets.begin(&gpu.device, &mut encoder, (width, height), Color::WHITE, into);
        self.draw(&mut pass, picture, strokes.len() as u32);
        drop(pass);
        gpu.queue.submit([encoder.finish()]);
    }

    fn upload_changes(&mut self, gpu: &Gpu, scene: &Scene) {
        self.meshes.retain(|key, _| scene.shape(*key).is_some());
        self.bodies.retain(|id, _| scene.get(id).is_some());
        for (id, body) in scene.iter() {
            self.meshes.entry(body.shape.source.key()).or_insert_with(|| MeshBuffers::new(gpu, &body.shape));
            if let Some(buffers) = self.bodies.get_mut(id) {
                buffers.upload_changes(gpu, body);
            } else {
                self.bodies.insert(id.to_owned(), BodyBuffers::new(gpu, &self.pipelines.uniforms, body));
            }
        }
    }

    fn draw(&self, pass: &mut RenderPass, picture: &Picture, stroke_count: u32) {
        pass.set_bind_group(0, &self.frame, &[]);
        pass.set_pipeline(&self.pipelines.background);
        pass.draw(0..3, 0..1);

        let shown = self.in_drawing_order(picture.scene);
        self.draw_faces(pass, &shown, &picture.lens);

        pass.set_pipeline(&self.pipelines.face_tint);
        let Styles { selected_face, hover_face, selected_edge, hover_edge, .. } = &self.styles;
        self.draw_highlights(pass, picture, selected_face, hover_face, |pass, mesh, pick| match pick.kind {
            PickKind::Face => {
                mesh.bind_faces(pass);
                mesh.draw_face(pass, pick.index);
            }
            PickKind::Body => {
                mesh.bind_faces(pass);
                mesh.draw_faces(pass);
            }
            PickKind::Edge => {}
        });

        pass.set_pipeline(&self.pipelines.edges);
        pass.set_bind_group(2, &self.styles.edge, &[]);
        for Shown { own, mesh, .. } in shown.iter().filter(|shown| shown.mesh.has_edges()) {
            pass.set_bind_group(1, &own.uniform, &[]);
            mesh.draw_edges(pass);
        }
        self.draw_highlights(pass, picture, selected_edge, hover_edge, |pass, mesh, pick| {
            if pick.kind == PickKind::Edge {
                mesh.draw_edge(pass, pick.index);
            }
        });

        pass.set_pipeline(&self.pipelines.triad);
        pass.set_vertex_buffer(0, self.triad.slice(..));
        pass.draw(0..4, 0..stroke_count);
    }

    /// Bodies in the order of their ids, except that each is followed by all others of the same shape. That way the
    /// buffers of a shape are bound only once.
    fn in_drawing_order<'a>(&'a self, scene: &'a Scene) -> Vec<Shown<'a>> {
        let mut first_places = HashMap::new();
        let mut placed: Vec<(usize, Shown)> = scene
            .iter()
            .enumerate()
            .filter_map(|(place, (id, body))| {
                let key = body.shape.source.key();
                let shown = Shown { body, own: self.bodies.get(id)?, mesh: self.meshes.get(&key)? };
                Some((*first_places.entry(key).or_insert(place), shown))
            })
            .collect();
        placed.sort_by_key(|(first_place, _)| *first_place);
        placed.into_iter().map(|(_, shown)| shown).collect()
    }

    /// Solid bodies first, then translucent ones from back to front.
    fn draw_faces(&self, pass: &mut RenderPass, shown: &[Shown], lens: &Lens) {
        let (translucent, solid): (Vec<&Shown>, Vec<&Shown>) =
            shown.iter().partition(|shown| shown.body.is_translucent());
        pass.set_pipeline(&self.pipelines.opaque_faces);
        for alike in solid.chunk_by(|a, b| std::ptr::eq(a.mesh, b.mesh)) {
            alike[0].mesh.bind_faces(pass);
            for Shown { own, mesh, .. } in alike {
                pass.set_bind_group(1, &own.uniform, &[]);
                mesh.draw_faces(pass);
            }
        }

        let depth = |shown: &Shown| -> f64 {
            shown.body.corners().iter().map(|corner| -lens.view.transform_point3(*corner).z).sum()
        };
        let mut translucent: Vec<(f64, &Shown)> = translucent.into_iter().map(|shown| (depth(shown), shown)).collect();
        translucent.sort_by(|(a, _), (b, _)| b.total_cmp(a));
        let Pipelines { translucent_fronts: fronts, translucent_backs: backs, .. } = &self.pipelines;
        for (_, Shown { body, own, mesh }) in translucent {
            pass.set_bind_group(1, &own.uniform, &[]);
            mesh.bind_faces(pass);
            // The far side of the body comes first, because it shows through the near one.
            for pipeline in if body.is_mirrored() { [fronts, backs] } else { [backs, fronts] } {
                pass.set_pipeline(pipeline);
                mesh.draw_faces(pass);
            }
        }
    }

    /// Hover comes last so it shows on a selected shape too.
    fn draw_highlights(
        &self,
        pass: &mut RenderPass,
        Picture { scene, highlight, .. }: &Picture,
        selected: &BindGroup,
        hover: &BindGroup,
        draw: impl Fn(&mut RenderPass, &MeshBuffers, &Pick),
    ) {
        for (picks, style) in [(&highlight.selected[..], selected), (highlight.hover.as_slice(), hover)] {
            pass.set_bind_group(2, style, &[]);
            for pick in picks {
                let Some(own) = self.bodies.get(&pick.body) else { continue };
                let Some(mesh) = scene.get(&pick.body).and_then(|body| self.meshes.get(&body.shape.source.key()))
                else {
                    continue;
                };
                pass.set_bind_group(1, &own.uniform, &[]);
                draw(pass, mesh, pick);
            }
        }
    }
}
