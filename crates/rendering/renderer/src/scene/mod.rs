mod body;
mod check;
mod shape;

pub(crate) use body::Body;
pub(crate) use check::MAX_ARRAY_BYTES;
pub(crate) use shape::Shape;

use std::{
    collections::{BTreeMap, HashMap, hash_map::Entry},
    sync::Arc,
};

use allsmith_mesh_data::{SceneBody, ShapeKey};
use glam::DVec3;

use crate::RenderError;
use check::check_placement;

/// The bodies on screen, by id. Kept in memory for picking and to refill a recreated device.
#[derive(Default)]
pub(crate) struct Scene {
    bodies: BTreeMap<String, Body>,
    /// Those that the bodies have, and no others.
    shapes: HashMap<ShapeKey, Arc<Shape>>,
}

impl Scene {
    /// Replaces everything, or nothing when a body is damaged.
    pub fn replace(&mut self, bodies: Vec<SceneBody>) -> Result<(), RenderError> {
        self.change(bodies, |shown, bodies| *shown = bodies)
    }

    /// Adds bodies, or replaces those with the same id. Changes nothing when one is damaged.
    pub fn update(&mut self, bodies: Vec<SceneBody>) -> Result<(), RenderError> {
        self.change(bodies, |shown, bodies| shown.extend(bodies))
    }

    pub fn remove(&mut self, id: &str) {
        self.bodies.remove(id);
        self.drop_unused_shapes();
    }

    pub fn get(&self, id: &str) -> Option<&Body> {
        self.bodies.get(id)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &Body)> {
        self.bodies.iter().map(|(id, body)| (id.as_str(), body))
    }

    pub fn shape(&self, key: ShapeKey) -> Option<&Arc<Shape>> {
        self.shapes.get(&key)
    }

    /// Corner points of a box around each body, enough to frame the scene.
    pub fn corners(&self) -> impl Iterator<Item = DVec3> {
        self.bodies.values().flat_map(|body| body.corners())
    }

    fn change(
        &mut self,
        bodies: Vec<SceneBody>,
        apply: impl FnOnce(&mut BTreeMap<String, Body>, BTreeMap<String, Body>),
    ) -> Result<(), RenderError> {
        let checked: Result<_, _> = bodies.into_iter().map(|body| self.checked(body)).collect();
        let result = checked.map(|bodies| apply(&mut self.bodies, bodies));
        self.drop_unused_shapes();
        result
    }

    fn checked(&mut self, body: SceneBody) -> Result<(String, Body), RenderError> {
        match self.shape_of(&body) {
            Ok(shape) => Ok((body.id, Body::new(shape, &body.transform, body.color))),
            Err(reason) => Err(RenderError::BadMesh { body: body.id, reason }),
        }
    }

    /// The shape is checked only when it comes for the first time. Fails with what is wrong with the body.
    fn shape_of(&mut self, body: &SceneBody) -> Result<Arc<Shape>, String> {
        check_placement(body)?;
        Ok(Arc::clone(match self.shapes.entry(body.shape.key()) {
            Entry::Occupied(known) => known.into_mut(),
            Entry::Vacant(free) => free.insert(Arc::new(Shape::new(Arc::clone(&body.shape))?)),
        }))
    }

    fn drop_unused_shapes(&mut self) {
        self.shapes.retain(|_, shape| Arc::strong_count(shape) > 1);
    }
}
