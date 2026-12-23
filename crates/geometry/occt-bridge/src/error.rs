use thiserror::Error;

/// What OCCT reported, in its words or ours. The process and every existing shape stay usable.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{0}")]
pub struct OcctError(String);

impl From<cxx::Exception> for OcctError {
    fn from(exception: cxx::Exception) -> Self {
        Self(exception.what().to_owned())
    }
}
