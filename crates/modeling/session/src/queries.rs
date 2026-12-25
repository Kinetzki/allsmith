//! Read-only questions about the current model.

use std::{
    collections::HashMap,
    iter,
    sync::{Arc, OnceLock},
};

use allsmith_doc_model::{AssemblyId, Command, DrawingId, Member, ModelRef, PartId, Transform, ViewKind, apply};
use allsmith_kernel_proto::{Kernel, KernelError, KernelRequest, KernelResponse, Overlap, PlacedState, Topology};
use allsmith_mesh_data::SceneBody;
use allsmith_rebuilder::{BuiltPart, Edit, ShownBody, solve_sketch};
use allsmith_sheet_model::RenderedSheet;

use crate::{
    Actor, BomRow, BoxedComponent, ErrorCode, Interference, InterferenceReport, PartState, Session, SessionError,
    bodies::{AssemblyBodies, AssemblyBody},
    live_kernel::LiveKernel,
    model::{Model, Shown, not_found, part_state},
    scene,
    workshop::{Workshop, placed_by},
};

impl Session {
    /// Of a part or of the plate of a board that stands in an assembly.
    pub fn topology(&self, of: impl Into<Member>) -> Result<Arc<Topology>, SessionError> {
        self.current.read().model.topology(of.into())
    }

    pub fn bodies(&self, part: PartId) -> Result<Arc<Vec<ShownBody>>, SessionError> {
        self.current.read().model.bodies(part)
    }

    /// Bodies ready to draw.
    pub fn part_scene(&self, part: PartId) -> Result<Vec<SceneBody>, SessionError> {
        let bodies = self.bodies(part)?;
        Ok(bodies.iter().map(|body| scene::of_part(None, body, &Transform::IDENTITY)).collect())
    }

    /// Components whose 3D shapes are still loading are boxes, and `ShapesLoaded` says when to look again.
    pub fn assembly_scene(&self, assembly: AssemblyId) -> Result<Vec<SceneBody>, SessionError> {
        assembly_scene(&self.shown_model(), assembly)
    }

    /// The same after waiting for 3D shapes, but for 45 seconds at most.
    pub fn loaded_assembly_scene(&self, assembly: AssemblyId) -> Result<Vec<SceneBody>, SessionError> {
        assembly_scene(&self.loaded_model(&[assembly])?, assembly)
    }

    /// The components of its boards that a box stands in for.
    pub fn boxed_components(&self, assembly: AssemblyId) -> Result<Vec<BoxedComponent>, SessionError> {
        self.shown_model().boxed_components(assembly)
    }

    /// The part with its sketches as they would be after `commands`. Changes nothing, and leaves
    /// everything built on the sketches as it is, so it can keep up with a drag.
    pub fn preview_sketches(&self, part: PartId, commands: &[Command]) -> Result<PartState, SessionError> {
        let model = &self.current.read().model;
        let mut built = BuiltPart::clone(model.built_part(part)?);
        let mut project = Arc::clone(&model.project);
        for command in commands {
            let sketch = match command {
                Command::EditSketch { part: target, sketch, .. } if *target == part => *sketch,
                _ => {
                    let message = "a preview takes only edits of the part's sketches";
                    return Err(SessionError::new(ErrorCode::InvalidArgs, message));
                }
            };
            project = Arc::new(apply(&project, command)?);
            if let Some(part) = project.part(part) {
                let placed = placed_by(command);
                solve_sketch(part, Edit { feature: sketch, placed: &placed }, &mut built)?;
            }
        }
        Ok(part_state(&built))
    }

    /// Waits for 3D shapes that are still loading, but for 45 seconds at most (A180).
    pub fn interference(&self, assembly: AssemblyId) -> Result<InterferenceReport, SessionError> {
        interference(&self.workshop, &self.loaded_model(&[assembly])?, assembly)
    }

    /// One row per part or board, in the order in which they first appear. Deleted ones are left out.
    pub fn bill_of_materials(&self, assembly: AssemblyId) -> Result<Vec<BomRow>, SessionError> {
        self.current.read().model.bill_of_materials(assembly)
    }

    pub fn render_drawing(&self, drawing: DrawingId) -> Result<RenderedSheet, SessionError> {
        render_drawing(&self.workshop, &self.shown_model(), drawing)
    }

    /// The current version with the 3D shapes that are loaded by now.
    pub(crate) fn shown_model(&self) -> Model {
        self.workshop.with_loaded_shapes(&self.current.read().model)
    }

    /// The same after waiting for the shapes in these assemblies.
    pub(crate) fn loaded_model(&self, assemblies: &[AssemblyId]) -> Result<Model, SessionError> {
        let is_enough = || {
            let model = self.shown_model();
            !assemblies.iter().any(|assembly| model.is_waiting_for_shapes(*assembly))
        };
        self.workshop.loader.wait(&is_enough, &|| self.admission().check(Actor::User))?;
        Ok(self.shown_model())
    }
}

fn assembly_scene(model: &Model, assembly: AssemblyId) -> Result<Vec<SceneBody>, SessionError> {
    let mut scene = Vec::new();
    for placed in model.placed(model.assembly(assembly)?) {
        let instance = placed.instance.id;
        match placed.shown {
            Shown::Part(built) => {
                let bodies = built.bodies.iter();
                scene.extend(bodies.map(|body| scene::of_part(Some(instance), body, &placed.transform)));
            }
            Shown::Board(board) => scene.extend(scene::of_board(instance, board, &placed.transform)),
        }
    }
    Ok(scene)
}

/// Compares everything in an assembly, but not what lies on a board with the rest of that board (A139).
pub(crate) fn interference(
    workshop: &Workshop,
    model: &Model,
    assembly: AssemblyId,
) -> Result<InterferenceReport, SessionError> {
    let AssemblyBodies { bodies, unknown_heights, boxes } = model.assembly_bodies(assembly)?;
    let state = model.built.assemblies.get(&assembly);
    let without_body = state.map(|state| state.without_body.clone()).unwrap_or_default();
    let mut report = InterferenceReport { overlaps: Vec::new(), unknown_heights, boxes, without_body };
    let instances = (0..).zip(bodies.chunk_by(|a, b| a.instance == b.instance));
    let groups: Vec<u32> = instances.flat_map(|(group, bodies)| iter::repeat_n(group, bodies.len())).collect();
    if groups.last().is_none_or(|last| *last == 0) {
        return Ok(report);
    }
    let items: Vec<PlacedState> = bodies.iter().map(|body| body.placed.clone()).collect();
    let kernel = LiveKernel { workshop, model };
    let overlaps = overlaps(&kernel, &items, &groups, &|| workshop.loader.let_changes_go_first())?;
    report.overlaps = by_component(&bodies, &overlaps)?;
    Ok(report)
}

/// A component can have several shapes, but it is one thing that collides.
fn by_component(bodies: &[AssemblyBody], overlaps: &[Overlap]) -> Result<Vec<Interference>, KernelError> {
    let body = |index: u32| bodies.get(index as usize).ok_or(KernelError::Crash);
    let mut found: Vec<Interference> = Vec::new();
    let mut known = HashMap::new();
    for Overlap { a, b, volume } in overlaps {
        let (a, b) = (body(*a)?, body(*b)?);
        let place = *known.entry([a, b].map(|body| (body.instance, &body.component))).or_insert(found.len());
        match found.get_mut(place) {
            Some(interference) => interference.volume += volume,
            None => found.push(Interference {
                a: a.instance,
                a_component: a.component.clone(),
                b: b.instance,
                b_component: b.component.clone(),
                volume: *volume,
            }),
        }
    }
    Ok(found)
}

/// Compares every item with those of other groups. The worker does it in portions, and `before_each` lets others at it
/// in between.
fn overlaps(
    kernel: &impl Kernel,
    items: &[PlacedState],
    groups: &[u32],
    before_each: &dyn Fn(),
) -> Result<Vec<Overlap>, KernelError> {
    let (mut overlaps, mut from) = (Vec::new(), 0);
    loop {
        before_each();
        let request = KernelRequest::Interference { items: items.to_vec(), groups: groups.to_vec(), from };
        let KernelResponse::Overlaps { found, next } = kernel.call(request)? else {
            return Err(KernelError::Crash);
        };
        overlaps.extend(found);
        match next {
            None => return Ok(overlaps),
            Some(next) if next > from => from = next,
            // Asking for the same pairs over and over would never end.
            Some(_) => return Err(KernelError::Crash),
        }
    }
}

pub(crate) fn render_drawing(
    workshop: &Workshop,
    model: &Model,
    drawing: DrawingId,
) -> Result<RenderedSheet, SessionError> {
    let drawing = model.project.drawing(drawing).ok_or_else(|| not_found("drawing", drawing))?;
    let kernel = LiveKernel { workshop, model };
    Ok(allsmith_drawing_engine::render(drawing, model.project.units, model, &kernel))
}

/// The assemblies that a drawing shows.
pub(crate) fn drawn_assemblies(model: &Model, drawing: DrawingId) -> Vec<AssemblyId> {
    let views = model.project.drawing(drawing).into_iter().flat_map(|drawing| &drawing.views);
    let shown = views.filter_map(|view| match view.kind {
        ViewKind::Base { model: ModelRef::Assembly(assembly), .. } => Some(assembly),
        _ => None,
    });
    shown.collect()
}

/// Like `render_drawing`, but a sheet with a view missing because the worker died is no sheet to
/// hand out. Views that fail for a reason in the model stay marked on it.
pub(crate) fn finished_drawing(
    workshop: &Workshop,
    model: &Model,
    drawing: DrawingId,
) -> Result<RenderedSheet, SessionError> {
    let kernel = Watched { kernel: LiveKernel { workshop, model }, death: OnceLock::new() };
    let drawing = model.project.drawing(drawing).ok_or_else(|| not_found("drawing", drawing))?;
    let sheet = allsmith_drawing_engine::render(drawing, model.project.units, model, &kernel);
    kernel.death.into_inner().map_or(Ok(sheet), |death| Err(death.into()))
}

/// Remembers the first time the worker did not survive a request.
struct Watched<'a> {
    kernel: LiveKernel<'a>,
    death: OnceLock<KernelError>,
}

impl Kernel for Watched<'_> {
    fn call(&self, request: KernelRequest) -> Result<KernelResponse, KernelError> {
        self.kernel.call(request).inspect_err(|error| {
            if matches!(error, KernelError::Crash | KernelError::Timeout | KernelError::Unavailable { .. }) {
                self.death.get_or_init(|| error.clone());
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use allsmith_kernel_proto::{ShapeFile, StateId};

    use super::*;
    use crate::testing::FakeKernel;

    #[test]
    fn interference_is_put_together_from_portions() {
        let (kernel, state) = (FakeKernel::new(), StateId([1; 32]));
        let shape = ShapeFile::Step { file: b"a box of 10 mm".to_vec(), scale: [1.0; 3] };
        kernel.call(KernelRequest::LoadShape { output: state, shape }).unwrap();
        let items = [0.0, 5.0, 50.0, 9.0].map(|x| {
            let transform = Transform { translation: [x, 0.0, 0.0], ..Transform::IDENTITY };
            PlacedState { name: "box".into(), state, transform }
        });
        let shared = |a: u32, b: u32, width: f64| Overlap { a, b, volume: width * 100.0 };
        let expected = Ok(vec![shared(0, 1, 5.0), shared(0, 3, 1.0), shared(1, 3, 6.0)]);
        let portions = Cell::new(0);
        let overlaps = |groups| overlaps(&kernel, &items, groups, &|| portions.set(portions.get() + 1));
        let apart = &[0, 1, 2, 3];
        assert_eq!(overlaps(apart), expected);
        for (pairs, calls) in [(1, 6), (4, 2), (6, 1), (100, 1)] {
            kernel.compare_in_portions(pairs);
            kernel.reset_counts();
            portions.set(0);
            assert_eq!(overlaps(apart), expected, "{pairs} pairs at a time");
            assert_eq!([kernel.calls(), portions.get()], [calls; 2], "{pairs} pairs at a time");
        }
        assert_eq!(overlaps(&[0, 0, 1, 1]), Ok(vec![shared(0, 3, 1.0), shared(1, 3, 6.0)]));
        kernel.compare_in_portions(0);
        assert_eq!(overlaps(apart), Err(KernelError::Crash));
    }
}
