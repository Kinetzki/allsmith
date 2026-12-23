//! Read-only questions about the current model.

use std::sync::{Arc, OnceLock};

use allsmith_doc_model::{AssemblyId, Command, DrawingId, PartId, Transform, apply};
use allsmith_kernel_proto::{BodyMesh, Kernel, KernelError, KernelRequest, KernelResponse, Topology};
use allsmith_mesh_data::SceneBody;
use allsmith_rebuilder::{BuiltPart, Edit, solve_sketch};
use allsmith_sheet_model::RenderedSheet;

use crate::{
    BomRow, ErrorCode, Interference, PartState, Session, SessionError,
    live_kernel::LiveKernel,
    model::{Model, not_found, part_state},
    scene,
    workshop::{Workshop, placed_by},
};

impl Session {
    pub fn topology(&self, part: PartId) -> Result<Arc<Topology>, SessionError> {
        self.board.read().model.topology(part)
    }

    pub fn meshes(&self, part: PartId) -> Result<Arc<Vec<BodyMesh>>, SessionError> {
        self.board.read().model.meshes(part)
    }

    /// Bodies ready to draw. Scene ids are `<feature>:<index>`.
    pub fn part_scene(&self, part: PartId) -> Result<Vec<SceneBody>, SessionError> {
        let meshes = self.meshes(part)?;
        Ok(meshes.iter().map(|body| scene::body(None, body, &Transform::IDENTITY)).collect())
    }

    /// Scene ids are `<instance>/<feature>:<index>`.
    pub fn assembly_scene(&self, assembly: AssemblyId) -> Result<Vec<SceneBody>, SessionError> {
        let model = &self.board.read().model;
        let bodies = model.placed(model.assembly(assembly)?).flat_map(|placed| {
            let meshes = placed.built.meshes.iter();
            meshes.map(move |body| scene::body(Some(placed.instance.id), body, &placed.transform))
        });
        Ok(bodies.collect())
    }

    /// The part with its sketches as they would be after `commands`. Changes nothing, and leaves
    /// everything built on the sketches as it is, so it can keep up with a drag.
    pub fn preview_sketches(&self, part: PartId, commands: &[Command]) -> Result<PartState, SessionError> {
        let model = &self.board.read().model;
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

    pub fn interference(&self, assembly: AssemblyId) -> Result<Vec<Interference>, SessionError> {
        interference(&self.workshop, &self.board.read().model, assembly)
    }

    /// One row per part, in the order the parts first appear. Instances of deleted parts are left out.
    pub fn bill_of_materials(&self, assembly: AssemblyId) -> Result<Vec<BomRow>, SessionError> {
        self.board.read().model.bill_of_materials(assembly)
    }

    pub fn render_drawing(&self, drawing: DrawingId) -> Result<RenderedSheet, SessionError> {
        render_drawing(&self.workshop, &self.board.read().model, drawing)
    }
}

pub(crate) fn interference(
    workshop: &Workshop,
    model: &Model,
    assembly: AssemblyId,
) -> Result<Vec<Interference>, SessionError> {
    let placed = model.placed(model.assembly(assembly)?);
    let (instances, items): (Vec<_>, Vec<_>) =
        placed.filter_map(|placed| Some((placed.instance.id, placed.state()?))).unzip();
    if items.len() < 2 {
        return Ok(Vec::new());
    }
    let kernel = LiveKernel { workshop, model };
    let KernelResponse::Overlaps(overlaps) = kernel.call(KernelRequest::Interference { items })? else {
        return Err(KernelError::Crash.into());
    };
    let instance = |index: u32| instances.get(index as usize).copied().ok_or(KernelError::Crash);
    let found = overlaps
        .iter()
        .map(|overlap| Ok(Interference { a: instance(overlap.a)?, b: instance(overlap.b)?, volume: overlap.volume }));
    found.collect()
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
