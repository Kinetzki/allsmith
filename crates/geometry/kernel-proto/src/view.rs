use allsmith_doc_model::{Point2, Point3, ViewLines};
use serde::{Deserialize, Serialize};

/// An orthographic view looking along `-toward_viewer`. In view coordinates X is
/// `up × toward_viewer`, Y is `up`, and the origin is the projected model origin.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ViewRequest {
    pub toward_viewer: Point3,
    pub up: Point3,
    pub section: Option<SectionPlane>,
    pub lines: ViewLines,
    /// Lines follow the triangles of the bodies and not their surfaces. Of many bodies or a thread they are there in a
    /// fraction of the time, and may be 0.05 mm off.
    pub from_triangles: bool,
}

impl ViewRequest {
    /// The whole model with the usual lines, along its surfaces.
    pub const fn new(toward_viewer: Point3, up: Point3) -> Self {
        Self { toward_viewer, up, section: None, lines: ViewLines::USUAL, from_triangles: false }
    }
}

/// Material on the side `normal` points to is removed.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SectionPlane {
    pub origin: Point3,
    pub normal: Point3,
}

pub type Polyline = Vec<Point2>;

/// Millimetres at model scale. `cut_faces` are closed loops, outer boundary first.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ProjectedView {
    pub visible: Vec<Polyline>,
    /// Empty unless they were asked for.
    pub hidden: Vec<Polyline>,
    /// Visible edges where two faces join smoothly. Empty unless they were asked for.
    pub smooth: Vec<Polyline>,
    pub cut_faces: Vec<Vec<Polyline>>,
}
