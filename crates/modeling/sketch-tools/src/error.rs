use allsmith_doc_model::Point2;
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum ToolError {
    #[error("{field} {reason}")]
    Invalid { field: &'static str, reason: String },
    #[error("two curves have to end in this point, and at an angle")]
    NotACorner,
    /// `at_most` is 0 when not even the smallest one fits.
    #[error("{}", too_large(*at_most))]
    TooLarge { at_most: f64 },
    #[error("it is too narrow at ({:.3}, {:.3}); {}", at[0], at[1], too_large(*at_most))]
    TooNarrow { at: Point2, at_most: f64 },
    #[error("only a line, an arc or a circle can be trimmed")]
    NothingToTrim,
    #[error("a curve that follows an edge of the body cannot be changed; let go of the edge first")]
    FollowsEdge,
    #[error("choose one closed outline, or one open chain of lines and arcs without a branch")]
    NotOneChain,
    #[error("the result would cross itself at ({:.3}, {:.3})", at[0], at[1])]
    Crosses { at: Point2 },
}

fn too_large(at_most: f64) -> String {
    let at_most = (at_most * 1e3).floor() / 1e3;
    if at_most > 0.0 { format!("this does not fit, at most {at_most} mm do") } else { "there is no room for it".into() }
}

pub(crate) fn invalid(field: &'static str, reason: impl Into<String>) -> ToolError {
    ToolError::Invalid { field, reason: reason.into() }
}
