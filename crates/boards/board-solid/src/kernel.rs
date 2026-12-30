//! What every request to the kernel needs.

use allsmith_doc_model::Transform;
use allsmith_kernel_proto::{Kernel, KernelError, KernelRequest, KernelResponse, PlacedState, StateId};

/// Whether the kernel holds this state. It is also the last that the kernel forgets then.
pub(crate) fn holds(kernel: &dyn Kernel, state: StateId) -> Result<bool, KernelError> {
    // There is nothing to compare a single item with, so this only looks it up.
    let items = vec![PlacedState { name: String::new(), state, transform: Transform::IDENTITY }];
    match kernel.call(KernelRequest::Interference { items, groups: vec![0], gap: 0.0, from: 0 }) {
        Ok(KernelResponse::Overlaps { .. }) => Ok(true),
        Ok(other) => Err(unexpected(&other)),
        Err(KernelError::UnknownState) => Ok(false),
        Err(error) => Err(error),
    }
}

/// A worker that mixes up its answers is as good as crashed.
pub(crate) fn unexpected(answer: &KernelResponse) -> KernelError {
    tracing::error!(kind = ?std::mem::discriminant(answer), "the geometry worker answered another question");
    KernelError::Crash
}
