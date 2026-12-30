//! Turns errors into the failures that users see.

use allsmith_doc_model::FeatureId;
use allsmith_kernel_proto::{KernelError, KernelResponse, StateId};
use allsmith_sketch_solver::SketchError;
use serde_json::{Value, json};

use crate::{
    follow::Stray,
    status::{FailureCode, FeatureFailure},
};

pub(crate) fn failed(feature: FeatureId, code: FailureCode, message: impl Into<String>) -> FeatureFailure {
    FeatureFailure { feature, code, message: message.into(), details: Value::Null }
}

pub(crate) fn from_kernel(feature: FeatureId, error: &KernelError) -> FeatureFailure {
    let (code, details) = match error {
        KernelError::Rejected { .. } => (FailureCode::BuildFailed, Value::Null),
        KernelError::RefLost { reference } => (FailureCode::RefLost, json!({ "reference": reference })),
        KernelError::RefAmbiguous { reference } => (FailureCode::RefAmbiguous, json!({ "reference": reference })),
        KernelError::ImportFailed { .. } => (FailureCode::ImportFailed, Value::Null),
        // A worker that forgets a state right after a replay did not survive it.
        KernelError::UnknownState | KernelError::Crash => (FailureCode::KernelCrash, Value::Null),
        KernelError::Timeout => (FailureCode::KernelTimeout, Value::Null),
        KernelError::Unavailable { .. } => (FailureCode::KernelUnavailable, Value::Null),
    };
    FeatureFailure { details, ..failed(feature, code, error.to_string()) }
}

pub(crate) fn from_solver(feature: FeatureId, error: &SketchError) -> FeatureFailure {
    match error {
        SketchError::Conflict { constraints, .. } => FeatureFailure {
            details: json!({ "constraints": constraints }),
            ..failed(feature, FailureCode::SketchConflict, error.to_string())
        },
        SketchError::Unsolvable { .. } => failed(feature, FailureCode::BuildFailed, error.to_string()),
    }
}

/// Names all of the edges, so that all of them can be let go at once.
pub(crate) fn from_strays(sketch: FeatureId, strays: &[Stray]) -> FeatureFailure {
    let is_any = |code: &FailureCode| strays.iter().any(|stray| stray.code == *code);
    let code = [FailureCode::RefLost, FailureCode::RefAmbiguous].into_iter().find(is_any);
    let message = match strays {
        [only] => format!("an edge that the sketch follows {}", only.reason),
        _ => format!("{} edges that the sketch follows are gone or have another form", strays.len()),
    };
    let named =
        strays.iter().map(|stray| json!({ "entity": stray.curve, "reference": stray.edge, "reason": stray.reason }));
    let details = json!({ "edges": named.collect::<Vec<_>>() });
    FeatureFailure { details, ..failed(sketch, code.unwrap_or(FailureCode::BuildFailed), message) }
}

/// Why a feature cannot be edited on top of a broken one.
pub(crate) fn blocked(feature: FeatureId, cause: &FeatureFailure) -> FeatureFailure {
    if cause.code == FailureCode::KernelUnavailable {
        return FeatureFailure { feature, ..cause.clone() };
    }
    let message = format!("it depends on a feature that is broken ({}); repair that one first", cause.message);
    let details = json!({ "blocked_by": cause.feature });
    FeatureFailure { details, ..failed(feature, FailureCode::BuildFailed, message) }
}

pub(crate) fn unexpected(response: &KernelResponse, state: StateId) -> KernelError {
    let kind = std::mem::discriminant(response);
    tracing::error!(?kind, ?state, "the geometry worker answered another question");
    KernelError::Crash
}
