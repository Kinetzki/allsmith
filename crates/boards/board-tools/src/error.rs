use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ToolError {
    #[error("{name} is not on this board")]
    NotThere { name: String },
    /// Footprints without a component can share a reference.
    #[error("several footprints are called {name}, so name one by its `item`, such as loose:<uuid>")]
    Several { name: String },
    #[error("this needs at least {needed} components, and there {}", are(*given))]
    TooFew { needed: usize, given: usize },
    #[error("{field} {reason}")]
    Invalid { field: &'static str, reason: &'static str },
}

fn are(given: usize) -> String {
    match given {
        0 => "is none".into(),
        1 => "is one".into(),
        given => format!("are {given}"),
    }
}
