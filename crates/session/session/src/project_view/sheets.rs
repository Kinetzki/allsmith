//! Drawings as laid-out sheets.

use std::{collections::BTreeMap, sync::OnceLock};

use allsmith_doc_model::{AssemblyId, Drawing, DrawingId, ModelRef, ViewKind};
use allsmith_drawing_exporter::EncodeError;
use allsmith_flat_scene::FlatScene;
use allsmith_kernel_proto::{Kernel, KernelError, KernelRequest, KernelResponse};
use allsmith_sheet_model::RenderedSheet;

use super::ProjectView;
use crate::{
    SessionError,
    drawings::Models,
    live_kernel::LiveKernel,
    model::{Model, not_found},
};

impl ProjectView<'_> {
    pub fn render_drawing(&self, drawing: DrawingId) -> Result<RenderedSheet, SessionError> {
        self.check_may_go_on()?;
        let model = self.shown_model();
        self.rendered(&model, drawing, &self.kernel(&model))
    }

    /// The sheet as its PDF shows it, ready to draw.
    pub fn drawing_scene(&self, drawing: DrawingId) -> Result<FlatScene, SessionError> {
        Ok(allsmith_drawing_exporter::to_scene(&self.finished_drawing(drawing)?)?)
    }

    /// With all 3D shapes, for a file. A sheet with a view missing because the worker died is no sheet to hand out.
    /// Views that fail for a reason in the model stay marked on it.
    pub(crate) fn finished_drawing(&self, drawing: DrawingId) -> Result<RenderedSheet, SessionError> {
        let shown = self.model().project.drawing(drawing).into_iter().flat_map(shown_assemblies);
        let assemblies: Vec<AssemblyId> = shown.map(|(assembly, _)| assembly).collect();
        self.with_shapes(&assemblies, |model| {
            let kernel = Watched { kernel: self.kernel(model), death: OnceLock::new() };
            let sheet = self.rendered(model, drawing, &kernel)?;
            kernel.death.into_inner().map_or(Ok(sheet), |death| Err(death.into()))
        })
    }

    fn rendered(&self, model: &Model, drawing: DrawingId, kernel: &impl Kernel) -> Result<RenderedSheet, SessionError> {
        let drawing = model.project.drawing(drawing).ok_or_else(|| not_found("drawing", drawing))?;
        let mut ways = BTreeMap::new();
        for (assembly, exploded) in shown_assemblies(drawing) {
            // The view of a deleted one says so by itself.
            if exploded > 0.0 && model.project.assembly(assembly).is_some() {
                ways.insert(assembly, self.ways_in(model, assembly)?);
            }
        }
        let models = Models { model, ways };
        let sheet = allsmith_drawing_engine::render(drawing, model.project.units, &models, kernel);
        sheet.map_err(|damaged| EncodeError::from(damaged).into())
    }
}

/// Each with how far it is pulled apart.
fn shown_assemblies(drawing: &Drawing) -> impl Iterator<Item = (AssemblyId, f64)> {
    drawing.views.iter().filter_map(|view| match view.kind {
        ViewKind::Base { model: ModelRef::Assembly(assembly), exploded, .. } => Some((assembly, exploded)),
        _ => None,
    })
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
