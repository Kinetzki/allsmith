use allsmith_doc_model::Point2;
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum SketchError {
    #[error("the sketch uses a point that it does not contain")]
    MissingPoint,
    #[error("a curve in the sketch has no length")]
    NoLength,
    #[error("the ends of an arc are not at the same distance from its centre")]
    UnevenArc,
    #[error("the sketch has no closed profile")]
    NoProfile,
    #[error("the profile is open at ({:.3}, {:.3})", at[0], at[1])]
    Open { at: Point2 },
    #[error("more than two curves meet at ({:.3}, {:.3}); a profile needs simple closed loops", at[0], at[1])]
    Branch { at: Point2 },
    #[error("the sketch has no closed outline")]
    NoOutline,
    #[error("the outline is open at ({:.3}, {:.3})", at[0], at[1])]
    OutlineOpen { at: Point2 },
    #[error("more than two curves meet at ({:.3}, {:.3}); an outline needs simple closed loops", at[0], at[1])]
    OutlineBranch { at: Point2 },
    #[error("the outline crosses or touches itself at ({:.3}, {:.3})", at[0], at[1])]
    OutlineCrosses { at: Point2 },
    #[error("the sketch has more than one outline; another one is at ({:.3}, {:.3})", at[0], at[1])]
    SeveralOutlines { at: Point2 },
    #[error("the path must be one connected line of curves")]
    BrokenPath,
    #[error("the path must start or end on the plane of the profile; its nearest end is {} away", millimetres(*gap))]
    PathStartsAway { gap: f64 },
    #[error("the path must cross the plane of the profile; it stays {} away from it", millimetres(*gap))]
    PathPassesBy { gap: f64 },
    #[error("the path must lead out of the plane of the profile, not along it")]
    FlatPath,
}

/// Never 0 for a length that is not.
fn millimetres(length: f64) -> String {
    format!("{} mm", ((length * 1e3).round() / 1e3).max(1e-3))
}
