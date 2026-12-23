mod body;
mod check;

pub(crate) use body::Body;

use std::collections::BTreeMap;

use allsmith_mesh_data::SceneBody;
use glam::DVec3;

use crate::RenderError;

/// The bodies on screen, by id. Kept in memory for picking and to refill a recreated device.
#[derive(Default)]
pub(crate) struct Scene {
    bodies: BTreeMap<String, Body>,
}

impl Scene {
    /// Replaces everything, or nothing when a body is damaged.
    pub fn replace(&mut self, bodies: Vec<SceneBody>) -> Result<(), RenderError> {
        self.bodies = checked(bodies)?.collect();
        Ok(())
    }

    /// Adds bodies, or replaces those with the same id. Changes nothing when one is damaged.
    pub fn update(&mut self, bodies: Vec<SceneBody>) -> Result<(), RenderError> {
        self.bodies.extend(checked(bodies)?);
        Ok(())
    }

    pub fn remove(&mut self, id: &str) {
        self.bodies.remove(id);
    }

    pub fn get(&self, id: &str) -> Option<&Body> {
        self.bodies.get(id)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &Body)> {
        self.bodies.iter().map(|(id, body)| (id.as_str(), body))
    }

    /// Corner points of a box around each body, enough to frame the scene.
    pub fn corners(&self) -> impl Iterator<Item = DVec3> {
        self.bodies.values().flat_map(|body| body.corners())
    }
}

fn checked(bodies: Vec<SceneBody>) -> Result<impl Iterator<Item = (String, Body)>, RenderError> {
    bodies.iter().try_for_each(check::check_body)?;
    Ok(bodies.into_iter().map(|body| (body.id.clone(), Body::new(body))))
}
