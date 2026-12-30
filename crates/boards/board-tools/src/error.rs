use thiserror::Error;

use crate::words::counted;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ToolError {
    /// `what` is the kind of thing that was asked for, such as `component`.
    #[error("{name} is not on this board")]
    NotThere { what: &'static str, name: String },
    /// Footprints without a component can share a reference.
    #[error("several footprints are called {name}, so name one by its `item`, such as loose:<uuid>")]
    Several { name: String },
    #[error("this needs at least {}, and there {}", counted(*needed, "component"), are(*given))]
    TooFew { needed: usize, given: usize },
    #[error("{field} {reason}")]
    Invalid { field: &'static str, reason: String },
    /// Nobody waits for the result any more.
    #[error("the operation was cancelled")]
    NotWanted,
}

impl ToolError {
    pub(crate) fn invalid(field: &'static str, reason: impl Into<String>) -> Self {
        Self::Invalid { field, reason: reason.into() }
    }
}

fn are(given: usize) -> String {
    match given {
        0 => "is none".into(),
        1 => "is one".into(),
        given => format!("are {given}"),
    }
}
