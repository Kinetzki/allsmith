//! The geometry worker as queries see it: it always holds what the model needs, and draws each
//! view once.

use allsmith_kernel_proto::{Kernel, KernelError, KernelRequest, KernelResponse, StateId};

use crate::{model::Model, workshop::Workshop};

/// Builds the parts and boards in a request again when the worker lost them, because it restarted or
/// because undo brought back a version it has since dropped.
pub(crate) struct LiveKernel<'a> {
    pub workshop: &'a Workshop,
    pub model: &'a Model,
}

impl Kernel for LiveKernel<'_> {
    fn call(&self, request: KernelRequest) -> Result<KernelResponse, KernelError> {
        if !matches!(request, KernelRequest::ProjectView { .. } | KernelRequest::Sightings { .. }) {
            return self.answer(request);
        }
        if let Some(known) = self.workshop.views.get(&request) {
            return Ok(known);
        }
        let answer = self.answer(request.clone())?;
        self.workshop.views.keep(request, &answer);
        Ok(answer)
    }
}

impl LiveKernel<'_> {
    fn answer(&self, request: KernelRequest) -> Result<KernelResponse, KernelError> {
        match self.workshop.kernel.call(request.clone()) {
            Err(KernelError::UnknownState) => {
                self.restore(&states(&request))?;
                self.workshop.kernel.call(request)
            }
            result => result,
        }
    }

    fn restore(&self, needed: &[StateId]) -> Result<(), KernelError> {
        let mut parts =
            self.model.parts().filter(|(_, built)| built.states.values().any(|state| needed.contains(state)));
        parts.try_for_each(|(part, built)| self.workshop.rebuilder.restore(part, built, needed))?;
        let mut boards = self.model.built.solids.values().flatten();
        boards.try_for_each(|board| board.restore(needed, self.workshop.loader.shapes()))
    }
}

fn states(request: &KernelRequest) -> Vec<StateId> {
    match request {
        KernelRequest::Interference { items, .. }
        | KernelRequest::ProjectView { items, .. }
        | KernelRequest::Sightings { items, .. } => items.iter().map(|item| item.state).collect(),
        KernelRequest::Export { items, .. } => items.iter().map(|colored| colored.item.state).collect(),
        KernelRequest::Measure { pieces } => pieces.iter().map(|piece| piece.item.state).collect(),
        KernelRequest::Tessellate { state, .. }
        | KernelRequest::Topology { state }
        | KernelRequest::Outline { state, .. }
        | KernelRequest::Borders { state, .. } => vec![*state],
        KernelRequest::Build { input, .. } => input.iter().copied().collect(),
        KernelRequest::Ping | KernelRequest::LoadShape { .. } => Vec::new(),
    }
}
