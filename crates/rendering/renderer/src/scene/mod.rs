mod body;
mod check;
mod shape;

pub(crate) use body::Body;
pub(crate) use check::MAX_ARRAY_BYTES;
pub(crate) use shape::Shape;

use std::{
    collections::{BTreeMap, HashMap, hash_map::Entry},
    ops::Bound,
    sync::Arc,
};

use allsmith_mesh_data::{SceneBody, ShapeKey};
use glam::{DVec3, Vec3};

use crate::RenderError;
use check::{check_finite, check_placement};

/// The bodies on screen, by id. Kept in memory for picking and to refill a recreated device.
#[derive(Default)]
pub(crate) struct Scene {
    bodies: BTreeMap<String, Body>,
    /// Those that the bodies have, and no others.
    shapes: HashMap<ShapeKey, Arc<Shape>>,
    /// Where the bodies go whose names begin like this.
    ways: BTreeMap<String, DVec3>,
    /// How much of their ways they have gone, from 0 to 1.
    exploded: f64,
    /// Bodies whose names begin like one of these are hidden. In order, and none begins like another one.
    hidden: Vec<String>,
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

    /// Replaces all ways, or none when one is damaged.
    pub fn set_ways(&mut self, ways: BTreeMap<String, [f32; 3]>) -> Result<(), RenderError> {
        for (beginning, way) in &ways {
            check_finite("way", way).map_err(|reason| RenderError::BadMesh { body: beginning.clone(), reason })?;
        }
        self.ways = ways.into_iter().map(|(name, way)| (name, Vec3::from_array(way).as_dvec3())).collect();
        self.move_bodies();
        Ok(())
    }

    pub fn explode(&mut self, share: f64) {
        self.exploded = share;
        self.move_bodies();
    }

    /// Hides the bodies whose names begin like one of these, and shows all others.
    pub fn hide(&mut self, mut beginnings: Vec<String>) {
        beginnings.sort_unstable();
        beginnings.dedup_by(|longer, shorter| longer.starts_with(shorter.as_str()));
        self.hidden = beginnings;
        self.hide_bodies();
    }

    pub fn get(&self, id: &str) -> Option<&Body> {
        self.bodies.get(id)
    }

    /// All bodies, also hidden ones.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Body)> {
        self.bodies.iter().map(|(id, body)| (id.as_str(), body))
    }

    pub fn shape(&self, key: ShapeKey) -> Option<&Arc<Shape>> {
        self.shapes.get(&key)
    }

    /// Corner points of a box around each body that is not hidden, enough to frame the scene.
    pub fn corners(&self) -> impl Iterator<Item = DVec3> {
        self.bodies.values().filter(|body| !body.is_hidden).flat_map(|body| body.corners())
    }

    fn change(
        &mut self,
        bodies: Vec<SceneBody>,
        apply: impl FnOnce(&mut BTreeMap<String, Body>, BTreeMap<String, Body>),
    ) -> Result<(), RenderError> {
        let checked: Result<_, _> = bodies.into_iter().map(|body| self.checked(body)).collect();
        let result = checked.map(|bodies| apply(&mut self.bodies, bodies));
        self.drop_unused_shapes();
        self.move_bodies();
        self.hide_bodies();
        result
    }

    /// Puts every body where its way has led it so far.
    fn move_bodies(&mut self) {
        for (id, body) in &mut self.bodies {
            let nearest = self.ways.range::<str, _>((Bound::Unbounded, Bound::Included(id.as_str()))).next_back();
            let way = nearest.filter(|(beginning, _)| id.starts_with(*beginning)).map(|(_, way)| *way);
            body.move_by(way.unwrap_or_default() * self.exploded);
        }
    }

    fn hide_bodies(&mut self) {
        for (id, body) in &mut self.bodies {
            let nearest = self.hidden[..self.hidden.partition_point(|beginning| beginning <= id)].last();
            body.is_hidden = nearest.is_some_and(|beginning| id.starts_with(beginning.as_str()));
        }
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
