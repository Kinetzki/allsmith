use std::{
    cell::OnceCell,
    sync::atomic::{AtomicU64, Ordering},
};

use allsmith_mesh_data::{Mesh, SceneBody};
use glam::{DMat4, DVec3, Vec3};

use crate::spatial::{Bounds, EdgeIndex, FaceIndex};

/// A checked body.
pub(crate) struct Body {
    pub mesh: Mesh,
    pub color: [f32; 4],
    pub to_world: DMat4,
    pub to_local: DMat4,
    /// Differs for every body ever created, so graphics buffers can tell when they are out of date.
    pub revision: u64,
    /// In the body's own space.
    pub bounds: Bounds,
    faces: OnceCell<FaceIndex>,
    edges: OnceCell<EdgeIndex>,
}

impl Body {
    pub fn new(body: SceneBody) -> Self {
        static NEXT_REVISION: AtomicU64 = AtomicU64::new(0);
        let to_world = DMat4::from_cols_array(&body.transform.map(f64::from));
        let points = points(&body.mesh.positions).chain(points(&body.mesh.edge_positions));
        Self {
            bounds: Bounds::around(points),
            to_world,
            to_local: to_world.inverse(),
            color: body.color,
            mesh: body.mesh,
            revision: NEXT_REVISION.fetch_add(1, Ordering::Relaxed),
            faces: OnceCell::new(),
            edges: OnceCell::new(),
        }
    }

    /// The corners of a box around the body, in the world.
    pub fn corners(&self) -> [DVec3; 8] {
        self.bounds.corners().map(|corner| self.to_world.transform_point3(corner))
    }

    /// Built on first use, because most bodies are never under the cursor.
    pub fn faces(&self) -> &FaceIndex {
        self.faces.get_or_init(|| FaceIndex::new(&self.mesh))
    }

    pub fn edges(&self) -> &EdgeIndex {
        self.edges.get_or_init(|| EdgeIndex::new(&self.mesh))
    }
}

fn points(values: &[f32]) -> impl Iterator<Item = DVec3> {
    values.as_chunks().0.iter().map(|point| Vec3::from_array(*point).as_dvec3())
}
