use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

use glam::{DMat4, DVec3};

use super::Shape;

/// A shape at its place.
pub(crate) struct Body {
    pub shape: Arc<Shape>,
    pub color: [f32; 4],
    pub to_world: DMat4,
    pub to_local: DMat4,
    /// Differs for every body ever created, so graphics buffers can tell when they are out of date.
    pub revision: u64,
}

impl Body {
    /// `transform` must be one that can be inverted.
    pub fn new(shape: Arc<Shape>, transform: &[f32; 16], color: [f32; 4]) -> Self {
        static NEXT_REVISION: AtomicU64 = AtomicU64::new(0);
        let to_world = DMat4::from_cols_array(&transform.map(f64::from));
        let revision = NEXT_REVISION.fetch_add(1, Ordering::Relaxed);
        Self { shape, color, to_world, to_local: to_world.inverse(), revision }
    }

    /// The corners of a box around the body, in the world.
    pub fn corners(&self) -> [DVec3; 8] {
        self.shape.bounds.corners().map(|corner| self.to_world.transform_point3(corner))
    }

    /// Whether the transform swaps the front and back of triangles.
    pub fn is_mirrored(&self) -> bool {
        self.to_world.determinant() < 0.0
    }

    pub fn is_translucent(&self) -> bool {
        self.color[3] < 1.0
    }
}
