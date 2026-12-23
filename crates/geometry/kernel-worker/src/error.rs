//! Short ways to refuse a request.

use allsmith_kernel_proto::KernelError;
use allsmith_occt_bridge::OcctError;

use crate::sketch::SketchError;

pub type Result<T> = std::result::Result<T, KernelError>;

pub fn rejected(reason: impl Into<String>) -> KernelError {
    KernelError::Rejected { reason: reason.into() }
}

impl From<SketchError> for Rejection {
    fn from(error: SketchError) -> Self {
        Self(error.to_string())
    }
}

impl From<OcctError> for Rejection {
    fn from(error: OcctError) -> Self {
        Self(error.to_string())
    }
}

/// Lets `?` turn errors of this crate and the bridge into a refusal with their text.
pub struct Rejection(String);

impl From<Rejection> for KernelError {
    fn from(rejection: Rejection) -> Self {
        rejected(rejection.0)
    }
}

/// Adds what was being attempted to an error's own text.
pub trait Attempt<T> {
    fn attempt(self, what: &str) -> Result<T>;
}

impl<T, E: std::fmt::Display> Attempt<T> for std::result::Result<T, E> {
    fn attempt(self, what: &str) -> Result<T> {
        self.map_err(|error| rejected(format!("{what}: {error}")))
    }
}

/// A length for a message, never 0 for one that is not.
pub fn millimetres(length: f64) -> String {
    format!("{} mm", ((length * 1e3).round() / 1e3).max(1e-3))
}

/// Numbers are checked again here because the bridge hands them to OCCT as they are.
pub fn positive(what: &str, value: f64) -> Result<()> {
    if value.is_finite() && value > 0.0 { Ok(()) } else { Err(rejected(format!("{what} must be above 0"))) }
}
