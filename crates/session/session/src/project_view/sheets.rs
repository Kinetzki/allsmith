//! Drawings as laid-out sheets.

use std::sync::OnceLock;

use allsmith_doc_model::{AssemblyId, DrawingId, ModelRef, ViewKind};
use allsmith_flat_scene::FlatScene;
use allsmith_kernel_proto::{Kernel, KernelError, KernelRequest, KernelResponse};
use allsmith_sheet_model::RenderedSheet;

use super::ProjectView;
use crate::{
    SessionError,
    live_kernel::LiveKernel,
    model::{Model, not_found},
};

impl ProjectView<'_> {
    pub fn render_drawing(&self, drawing: DrawingId) -> Result<RenderedSheet, SessionError> {
        self.check_may_go_on()?;
        let model = self.shown_model();
        rendered(&model, drawing, &self.kernel(&model))
    }

    /// The sheet as its PDF shows it, ready to draw.
    pub fn drawing_scene(&self, drawing: DrawingId) -> Result<FlatScene, SessionError> {
        Ok(allsmith_drawing_exporter::to_scene(&self.finished_drawing(drawing)?)?)
    }

    /// With all 3D shapes, for a file. A sheet with a view missing because the worker died is no sheet to hand out.
    /// Views that fail for a reason in the model stay marked on it.
    pub(crate) fn finished_drawing(&self, drawing: DrawingId) -> Result<RenderedSheet, SessionError> {
        self.with_shapes(&drawn_assemblies(self.model(), drawing), |model| {
            let kernel = Watched { kernel: self.kernel(model), death: OnceLock::new() };
            let sheet = rendered(model, drawing, &kernel)?;
            kernel.death.into_inner().map_or(Ok(sheet), |death| Err(death.into()))
        })
    }
}

fn rendered(model: &Model, drawing: DrawingId, kernel: &impl Kernel) -> Result<RenderedSheet, SessionError> {
    let drawing = model.project.drawing(drawing).ok_or_else(|| not_found("drawing", drawing))?;
    Ok(allsmith_drawing_engine::render(drawing, model.project.units, model, kernel))
}

fn drawn_assemblies(model: &Model, drawing: DrawingId) -> Vec<AssemblyId> {
    let views = model.project.drawing(drawing).into_iter().flat_map(|drawing| &drawing.views);
    let shown = views.filter_map(|view| match view.kind {
        ViewKind::Base { model: ModelRef::Assembly(assembly), .. } => Some(assembly),
        _ => None,
    });
    shown.collect()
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
