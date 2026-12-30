use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

use glam::{DMat4, DVec3};

use super::Shape;
use crate::spatial::{Plane, Rest};

/// A shape at its place, or on its way from there while the scene is exploded.
pub(crate) struct Body {
    pub shape: Arc<Shape>,
    pub color: [f32; 4],
    place: DMat4,
    /// To where the body is shown.
    pub to_world: DMat4,
    pub to_local: DMat4,
    /// Neither drawn nor picked nor framed.
    pub is_hidden: bool,
    /// Differs for every body ever created, so graphics buffers can tell when they are out of date.
    pub revision: u64,
}

impl Body {
    /// `transform` must be one that can be inverted.
    pub fn new(shape: Arc<Shape>, transform: &[f32; 16], color: [f32; 4]) -> Self {
        let place = DMat4::from_cols_array(&transform.map(f64::from));
        let to_local = place.inverse();
        Self { shape, color, place, to_world: place, to_local, is_hidden: false, revision: next_revision() }
    }

    /// Shows the body this far from its place.
    pub fn move_by(&mut self, distance: DVec3) {
        let to_world = DMat4::from_translation(distance) * self.place;
        if self.to_world != to_world {
            (self.to_world, self.to_local) = (to_world, to_world.inverse());
            self.revision = next_revision();
        }
    }

    /// The corners of a box around the body, in the world.
    pub fn corners(&self) -> [DVec3; 8] {
        self.shape.bounds.corners().map(|corner| self.to_world.transform_point3(corner))
    }

    /// What is to be seen of the body in a view that is cut open there.
    pub fn rest(&self, section: Option<Plane>) -> Rest {
        if self.is_hidden {
            return Rest::Nothing;
        }
        section.map_or(Rest::Whole, |section| section.seen_from(&self.to_world).rest_of(&self.shape.bounds))
    }

    /// The lines in which a section goes through the surface of the body, in the world.
    pub fn outline(&self, section: Plane) -> impl Iterator<Item = [f32; 6]> {
        let in_world = |end: DVec3| self.to_world.transform_point3(end).as_vec3().to_array();
        self.shape.crossings(section.seen_from(&self.to_world)).map(move |line| bytemuck::cast(line.map(in_world)))
    }

    /// Whether the transform swaps the front and back of triangles.
    pub fn is_mirrored(&self) -> bool {
        self.to_world.determinant() < 0.0
    }

    pub fn is_translucent(&self) -> bool {
        self.color[3] < 1.0
    }
}

fn next_revision() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    NEXT.fetch_add(1, Ordering::Relaxed)
}
