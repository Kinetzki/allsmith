use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::SceneShape;

/// A run of elements: triangle indices for a face, polyline points for an edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexRange {
    pub start: u32,
    pub count: u32,
}

/// One body. `faces[i]` and `edges[i]` describe the same shapes, in the same order, as the
/// body's topology, so a picked index leads straight to a persistent reference.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Mesh {
    /// Three floats per vertex, millimetres.
    pub positions: Vec<f32>,
    /// Three floats per vertex, unit length.
    pub normals: Vec<f32>,
    /// Three per triangle, counter-clockwise seen from outside.
    pub indices: Vec<u32>,
    /// Ranges into `indices`.
    pub faces: Vec<IndexRange>,
    /// Three floats per polyline point.
    pub edge_positions: Vec<f32>,
    /// Ranges of points (not floats) in `edge_positions`.
    pub edges: Vec<IndexRange>,
}

/// A shape placed in a scene. `transform` is a column-major 4x4 matrix.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneBody {
    pub id: String,
    pub transform: [f32; 16],
    /// Linear RGBA, for the faces of a shape that has no colours of its own.
    pub color: [f32; 4],
    pub shape: Arc<SceneShape>,
}

impl SceneBody {
    pub const IDENTITY: [f32; 16] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
}
