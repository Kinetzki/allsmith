use allsmith_doc_model::DocError;
use thiserror::Error;

/// `E` is the trouble of whatever provides the parts.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum DraftError<E> {
    #[error(transparent)]
    Refused(#[from] DocError),
    /// Several pins have the name (A124).
    #[error("{pin} could be any of the pins {}", numbers.join(", "))]
    AmbiguousPin { pin: String, numbers: Vec<String> },
    #[error("{0}")]
    Parts(E),
}

pub fn invalid(field: impl Into<String>, reason: impl Into<String>) -> DocError {
    DocError::InvalidArgs { field: field.into(), reason: reason.into() }
}

/// Lets an error name the field of a step instead of that of the edit which the step became.
pub fn renamed(error: DocError, field_of: impl FnOnce(&str) -> String) -> DocError {
    match error {
        DocError::InvalidArgs { field, reason } => invalid(field_of(&field), reason),
        DocError::SetupInvalid { field, reason } => DocError::SetupInvalid { field: field_of(&field), reason },
        other => other,
    }
}
