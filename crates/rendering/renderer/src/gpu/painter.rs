use std::collections::HashMap;

use allsmith_mesh_data::ShapeKey;
use bytemuck::{bytes_of, cast_slice};
use wgpu::{
    BindGroup, Buffer, BufferUsages, Color, CommandEncoderDescriptor, RenderPass, RenderPipeline, TextureFormat,
    TextureView,
};

use super::{
    Gpu,
    body_buffers::BodyBuffers,
    cut::Cutter,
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
    spatial::Rest,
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
    /// Made when a view is cut open for the first time.
    cutter: Option<Cutter>,
    format: TextureFormat,
}

/// A body of the scene with what is drawn for it.
struct Shown<'a> {
    body: &'a Body,
    own: &'a BodyBuffers,
    mesh: &'a MeshBuffers,
    /// Whether the section goes through it.
    is_cut: bool,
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
        Self { pipelines, styles, frame_buffer, frame, triad, meshes, bodies, targets, cutter: None, format }
    }

    /// Uploads what changed and submits one frame.
    pub(crate) fn paint(&mut self, gpu: &Gpu, picture: &Picture, into: &TextureView) {
        let Picture { lens, width, height, .. } = *picture;
        self.upload_changes(gpu, picture.scene);
        if let Some(section) = lens.section {
            let new = || Cutter::new(gpu, self.format, &self.pipelines.uniforms);
            self.cutter.get_or_insert_with(new).outline.upload_changes(gpu, section, picture.scene);
        }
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

        let cutter = picture.lens.section.and(self.cutter.as_ref());
        let shown = self.in_drawing_order(picture);
        self.draw_faces(pass, &shown, &picture.lens);

        let Styles { selected_face, hover_face, selected_edge, hover_edge, .. } = &self.styles;
        self.draw_highlights(pass, picture, selected_face, hover_face, |pass, shown, pick| {
            if pick.kind != PickKind::Edge {
                self.tint(pass, shown, pick);
            }
        });

        pass.set_pipeline(cutter.map_or(&self.pipelines.edges, |cutter| &cutter.edges));
        pass.set_bind_group(2, &self.styles.edge, &[]);
        for Shown { own, mesh, .. } in shown.iter().filter(|shown| shown.mesh.has_edges()) {
            pass.set_bind_group(1, &own.uniform, &[]);
            mesh.draw_edges(pass);
        }
        self.draw_highlights(pass, picture, selected_edge, hover_edge, |pass, shown, pick| {
            if pick.kind == PickKind::Edge {
                shown.mesh.draw_edge(pass, pick.index);
            }
        });

        if let Some(cutter) = cutter {
            pass.set_pipeline(&cutter.seal);
            pass.draw(0..3, 0..1);
            pass.set_pipeline(&self.pipelines.edges);
            pass.set_bind_group(1, &cutter.world, &[]);
            pass.set_bind_group(2, &cutter.outline_style, &[]);
            cutter.outline.draw(pass);
        }

        pass.set_pipeline(&self.pipelines.triad);
        pass.set_vertex_buffer(0, self.triad.slice(..));
        pass.draw(0..4, 0..stroke_count);
    }

    /// Nothing for a body that is not to be seen.
    fn shown<'a>(&'a self, id: &str, body: &'a Body, lens: &Lens) -> Option<Shown<'a>> {
        let rest = body.rest(lens.section);
        let (own, mesh) = (self.bodies.get(id)?, self.meshes.get(&body.shape.source.key())?);
        (rest != Rest::Nothing).then_some(Shown { body, own, mesh, is_cut: rest == Rest::Cut })
    }

    /// Bodies in the order of their ids, except that each is followed by all others of the same shape. That way the
    /// buffers of a shape are bound only once.
    fn in_drawing_order<'a>(&'a self, Picture { scene, lens, .. }: &Picture<'a>) -> Vec<Shown<'a>> {
        let mut first_places = HashMap::new();
        let mut placed: Vec<(usize, Shown)> = scene
            .iter()
            .enumerate()
            .filter_map(|(place, (id, body))| {
                let shown = self.shown(id, body, lens)?;
                Some((*first_places.entry(body.shape.source.key()).or_insert(place), shown))
            })
            .collect();
        placed.sort_by_key(|(first_place, _)| *first_place);
        placed.into_iter().map(|(_, shown)| shown).collect()
    }

    /// Solid bodies first, then translucent ones from back to front.
    fn draw_faces(&self, pass: &mut RenderPass, shown: &[Shown], lens: &Lens) {
        let (translucent, solid): (Vec<&Shown>, Vec<&Shown>) =
            shown.iter().partition(|shown| shown.body.is_translucent());
        let (cut, whole): (Vec<&Shown>, Vec<&Shown>) = solid.into_iter().partition(|shown| shown.is_cut);
        draw_bodies(pass, &self.pipelines.opaque_faces, &whole);
        if let Some(Cutter { outsides, insides, .. }) = &self.cutter {
            draw_bodies(pass, outsides, &cut);
            draw_bodies(pass, insides, &cut);
        }

        let depth = |shown: &Shown| -> f64 {
            shown.body.corners().iter().map(|corner| -lens.view.transform_point3(*corner).z).sum()
        };
        let mut translucent: Vec<(f64, &Shown)> = translucent.into_iter().map(|shown| (depth(shown), shown)).collect();
        translucent.sort_by(|(a, _), (b, _)| b.total_cmp(a));
        for (_, shown) in translucent {
            pass.set_bind_group(1, &shown.own.uniform, &[]);
            shown.mesh.bind_faces(pass);
            for pipeline in self.sides_of_glass(shown) {
                pass.set_pipeline(pipeline);
                shown.mesh.draw_faces(pass);
            }
        }
    }

    /// The far side of a translucent body comes first, because it shows through the near one.
    fn sides_of_glass(&self, Shown { body, is_cut, .. }: &Shown) -> [&RenderPipeline; 2] {
        let Pipelines { translucent_fronts: fronts, translucent_backs: backs, .. } = &self.pipelines;
        match &self.cutter {
            Some(cutter) if *is_cut => [&cutter.glass_insides, &cutter.glass_outsides],
            _ if body.is_mirrored() => [fronts, backs],
            _ => [backs, fronts],
        }
    }

    /// Colours a face or a whole body, whose cut belongs to it as well.
    fn tint(&self, pass: &mut RenderPass, Shown { mesh, is_cut, .. }: &Shown, pick: &Pick) {
        let is_whole = pick.kind == PickKind::Body;
        let pipelines = match &self.cutter {
            Some(cutter) if *is_cut => [Some(&cutter.outside_tint), is_whole.then_some(&cutter.inside_tint)],
            _ => [Some(&self.pipelines.face_tint), None],
        };
        mesh.bind_faces(pass);
        for pipeline in pipelines.into_iter().flatten() {
            pass.set_pipeline(pipeline);
            if is_whole {
                mesh.draw_faces(pass);
            } else {
                mesh.draw_face(pass, pick.index);
            }
        }
    }

    /// Hover comes last so it shows on a selected shape too.
    fn draw_highlights(
        &self,
        pass: &mut RenderPass,
        Picture { scene, lens, highlight, .. }: &Picture,
        selected: &BindGroup,
        hover: &BindGroup,
        draw: impl Fn(&mut RenderPass, &Shown, &Pick),
    ) {
        for (picks, style) in [(&highlight.selected[..], selected), (highlight.hover.as_slice(), hover)] {
            pass.set_bind_group(2, style, &[]);
            for pick in picks {
                let shown = scene.get(&pick.body).and_then(|body| self.shown(&pick.body, body, lens));
                let Some(shown) = shown else { continue };
                pass.set_bind_group(1, &shown.own.uniform, &[]);
                draw(pass, &shown, pick);
            }
        }
    }
}

/// Bodies with the same mesh must follow each other, which then is bound only once.
fn draw_bodies(pass: &mut RenderPass, pipeline: &RenderPipeline, shown: &[&Shown]) {
    pass.set_pipeline(pipeline);
    for alike in shown.chunk_by(|a, b| std::ptr::eq(a.mesh, b.mesh)) {
        alike[0].mesh.bind_faces(pass);
        for Shown { own, mesh, .. } in alike {
            pass.set_bind_group(1, &own.uniform, &[]);
            mesh.draw_faces(pass);
        }
    }
}
