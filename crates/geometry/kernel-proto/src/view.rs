use allsmith_doc_model::{Point2, Point3};
use serde::{Deserialize, Serialize};

/// An orthographic view looking along `-toward_viewer`. In view coordinates X is
/// `up × toward_viewer`, Y is `up`, and the origin is the projected model origin.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ViewRequest {
    pub toward_viewer: Point3,
    pub up: Point3,
    pub section: Option<SectionPlane>,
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
    pub hidden: Vec<Polyline>,
    pub cut_faces: Vec<Vec<Polyline>>,
}
