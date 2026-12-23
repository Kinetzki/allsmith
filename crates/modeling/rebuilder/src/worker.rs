//! Calls to the geometry worker, repeated from the first feature when it lost its states.

use std::cell::OnceCell;

use allsmith_doc_model::{Feature, FeatureId, FeatureKind};
use allsmith_kernel_proto::{Kernel, KernelError, KernelRequest, KernelResponse, SketchPlane, StateId};

use crate::{
    ImportSource,
    failure::{failed, from_kernel, unexpected},
    status::{FailureCode, FeatureFailure},
};

/// A feature that built, with the states before and after it.
pub(crate) struct Step {
    pub input: Option<StateId>,
    pub output: StateId,
    pub feature: Feature,
}

/// What the worker says about a feature that it built.
pub(crate) struct Report {
    pub sketch_plane: Option<SketchPlane>,
    pub remark: Option<String>,
}

pub(crate) enum StepError {
    Kernel(KernelError),
    /// The project's copy of an imported file cannot be read.
    Import(String),
}

impl StepError {
    fn of(self, feature: FeatureId) -> FeatureFailure {
        match self {
            Self::Kernel(error) => from_kernel(feature, &error),
            Self::Import(reason) => failed(feature, FailureCode::ImportFailed, reason),
        }
    }
}

pub(crate) struct Worker<'a> {
    kernel: &'a dyn Kernel,
    imports: &'a dyn ImportSource,
    /// Why no worker can be started. Trying again could take as long as it did the first time.
    unavailable: OnceCell<KernelError>,
}

impl<'a> Worker<'a> {
    pub fn new(kernel: &'a dyn Kernel, imports: &'a dyn ImportSource) -> Self {
        Self { kernel, imports, unavailable: OnceCell::new() }
    }

    /// The failure is that of `step`, or of one before it that the worker lost and cannot build
    /// again.
    pub fn build(&self, step: &Step, before: &[Step]) -> Result<Report, FeatureFailure> {
        self.on_top_of(before, step.feature.id, || self.send(step))
    }

    /// Asks about the state after the last of `steps`, which is that of `feature`. Failures are
    /// like those of `build`.
    pub fn ask(
        &self,
        request: &KernelRequest,
        steps: &[Step],
        feature: FeatureId,
    ) -> Result<KernelResponse, FeatureFailure> {
        self.on_top_of(steps, feature, || self.call(request.clone()).map_err(StepError::Kernel))
    }

    fn on_top_of<T>(
        &self,
        steps: &[Step],
        feature: FeatureId,
        request: impl Fn() -> Result<T, StepError>,
    ) -> Result<T, FeatureFailure> {
        let mut result = request();
        if matches!(result, Err(StepError::Kernel(KernelError::UnknownState))) {
            result = match self.replay(steps) {
                Ok(()) => request(),
                // Without a worker no step is to blame.
                Err((_, error @ StepError::Kernel(KernelError::Unavailable { .. }))) => Err(error),
                Err((step, error)) => return Err(error.of(step.feature.id)),
            };
        }
        result.map_err(|error| error.of(feature))
    }

    /// Fails with the step that cannot be built again.
    pub fn replay<'s>(&self, steps: &'s [Step]) -> Result<(), (&'s Step, StepError)> {
        tracing::info!(features = steps.len(), "replaying a part on a restarted geometry worker");
        steps.iter().try_for_each(|step| self.send(step).map(drop).map_err(|error| (step, error)))
    }

    fn send(&self, step: &Step) -> Result<Report, StepError> {
        let import = match &step.feature.kind {
            FeatureKind::Imported { file, .. } => Some(self.imports.read(file).map_err(StepError::Import)?),
            _ => None,
        };
        let request = KernelRequest::Build {
            input: step.input,
            output: step.output,
            feature: Box::new(step.feature.clone()),
            import,
        };
        match self.call(request).map_err(StepError::Kernel)? {
            KernelResponse::Built { sketch_plane, remark } => Ok(Report { sketch_plane, remark }),
            other => Err(StepError::Kernel(unexpected(&other, step.output))),
        }
    }

    fn call(&self, request: KernelRequest) -> Result<KernelResponse, KernelError> {
        if let Some(error) = self.unavailable.get() {
            return Err(error.clone());
        }
        let answer = self.kernel.call(request);
        if let Err(error @ KernelError::Unavailable { .. }) = &answer {
            self.unavailable.get_or_init(|| error.clone());
        }
        answer
    }
}
