use std::sync::{Arc, OnceLock};

use allsmith_mesh_data::{Mesh, SceneShape};
use glam::{DVec3, Vec3};

use super::check::check_shape;
use crate::spatial::{Bounds, EdgeIndex, FaceIndex, Sight, SurfaceHit};

/// A checked shape with everything that is worked out for it, for all bodies that look like it.
pub(crate) struct Shape {
    pub source: Arc<SceneShape>,
    pub bounds: Bounds,
    faces: OnceLock<FaceIndex>,
    edges: OnceLock<EdgeIndex>,
}

impl Shape {
    /// Fails with what is wrong with the shape.
    pub fn new(source: Arc<SceneShape>) -> Result<Self, String> {
        check_shape(&source)?;
        let mesh = source.mesh();
        let bounds = Bounds::around(points(&mesh.positions).chain(points(&mesh.edge_positions)));
        Ok(Self { source, bounds, faces: OnceLock::new(), edges: OnceLock::new() })
    }

    pub fn mesh(&self) -> &Mesh {
        self.source.mesh()
    }

    /// The first surface on a line of sight in the shape's own space.
    pub fn nearest_surface(&self, sight: &Sight) -> Option<SurfaceHit> {
        // Built on first use, because most shapes are never under the cursor.
        self.faces.get_or_init(|| FaceIndex::new(self.mesh())).nearest(self.mesh(), sight)
    }

    pub fn edges(&self) -> &EdgeIndex {
        self.edges.get_or_init(|| EdgeIndex::new(self.mesh()))
    }
}

fn points(values: &[f32]) -> impl Iterator<Item = DVec3> {
    values.as_chunks().0.iter().map(|point| Vec3::from_array(*point).as_dvec3())
}
