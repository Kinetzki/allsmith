use allsmith_doc_model::{Point2, Point3, ShapeRef};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// An edge as it is drawn in the plane of a sketch.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OutlinedEdge {
    /// As the part calls it now, or as it was asked for when it cannot be found.
    pub edge: ShapeRef,
    pub curve: Result<OutlineCurve, NotDrawn>,
}

/// In the coordinates of the plane, rounded to a billionth of a millimetre.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum OutlineCurve {
    /// Starts at the same end of the edge every time, however the part changes.
    Line {
        start: OutlineEnd,
        end: OutlineEnd,
    },
    /// Runs counter-clockwise.
    Arc {
        center: Point2,
        start: OutlineEnd,
        end: OutlineEnd,
    },
    Circle {
        center: Point2,
        radius: f64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct OutlineEnd {
    pub at: Point2,
    /// Tells whether edges share a corner of the body or only seem to meet in the plane.
    pub in_space: Point3,
}

/// Why an edge cannot be drawn, as the end of a sentence about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Error)]
pub enum NotDrawn {
    #[error("no longer exists")]
    Lost,
    #[error("now matches several edges")]
    Ambiguous,
    #[error("stands at a right angle to the sketch")]
    Point,
    #[error("is round and not parallel to the sketch")]
    Tilted,
    #[error("is neither straight nor round")]
    Free,
}
