use allsmith_mesh_data::Mesh;
use glam::Vec3;

use super::{Sight, hierarchy::Hierarchy};

const NO_FACE: u32 = u32::MAX;

/// Finds the triangle a line of sight meets first, and the face it belongs to.
pub(crate) struct FaceIndex {
    triangles: Hierarchy,
    face_of_triangle: Vec<u32>,
}

/// `face` is `None` where a triangle belongs to no face; it still hides what is behind it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SurfaceHit {
    pub face: Option<u32>,
    pub depth: f64,
    /// Whether the line of sight comes out of the body there.
    pub is_inside: bool,
}

impl FaceIndex {
    pub fn new(mesh: &Mesh) -> Self {
        let mut face_of_triangle = vec![NO_FACE; mesh.indices.len() / 3];
        for (face, range) in mesh.faces.iter().enumerate() {
            let first = range.start as usize / 3;
            face_of_triangle[first..first + range.count as usize / 3].fill(face as u32);
        }
        let boxes: Vec<[Vec3; 2]> = (0..face_of_triangle.len())
            .map(|triangle| {
                let [a, b, c] = corners(mesh, triangle);
                [a.min(b).min(c), a.max(b).max(c)]
            })
            .collect();
        Self { triangles: Hierarchy::new(&boxes), face_of_triangle }
    }

    /// `mesh` must be the one the index was made from, and `sight` in its space.
    pub fn nearest(&self, mesh: &Mesh, sight: &Sight) -> Option<SurfaceHit> {
        let exact_corners = |triangle: u32| corners(mesh, triangle as usize).map(|corner| corner.as_dvec3());
        let hit = |triangle| sight.crosses(exact_corners(triangle));
        let (triangle, depth) = self.triangles.nearest(|min, max| sight.enters(min, max), hit)?;
        let face = self.face_of_triangle[triangle as usize];
        let [a, b, c] = exact_corners(triangle);
        let is_inside = sight.direction.dot((b - a).cross(c - a)) > 0.0;
        Some(SurfaceHit { face: (face != NO_FACE).then_some(face), depth, is_inside })
    }
}

fn corners(mesh: &Mesh, triangle: usize) -> [Vec3; 3] {
    std::array::from_fn(|corner| {
        let vertex = mesh.indices[triangle * 3 + corner] as usize;
        Vec3::from_slice(&mesh.positions[vertex * 3..])
    })
}

#[cfg(test)]
mod tests {
    use allsmith_mesh_data::IndexRange;
    use glam::DVec3;

    use super::*;

    /// A row of squares facing +Z, one unit apart in height, with one face each.
    fn staircase(steps: u32) -> Mesh {
        let mut mesh = Mesh::default();
        for step in 0..steps {
            let (x, z) = (step as f32, step as f32);
            let first = step * 4;
            mesh.positions.extend([x, 0.0, z, x + 1.0, 0.0, z, x + 1.0, 1.0, z, x, 1.0, z]);
            mesh.indices.extend([0, 1, 2, 0, 2, 3].map(|corner| first + corner));
            mesh.faces.push(IndexRange { start: step * 6, count: 6 });
        }
        mesh
    }

    fn down_at(x: f64, y: f64) -> Sight {
        Sight { origin: DVec3::new(x, y, 1000.0), direction: DVec3::NEG_Z, near: 0.0, far: 2000.0 }
    }

    #[test]
    fn every_step_is_found_at_its_own_height() {
        let mesh = staircase(100);
        let index = FaceIndex::new(&mesh);
        for step in 0..100 {
            let hit = index.nearest(&mesh, &down_at(f64::from(step) + 0.3, 0.6));
            let depth = 1000.0 - f64::from(step);
            assert_eq!(hit, Some(SurfaceHit { face: Some(step), depth, is_inside: false }));
        }
        assert_eq!(index.nearest(&mesh, &down_at(-0.5, 0.5)), None);
    }

    #[test]
    fn a_triangle_without_a_face_still_hides_what_is_behind_it() {
        let mut mesh = staircase(1);
        mesh.positions.extend([0.0, 0.0, 5.0, 1.0, 0.0, 5.0, 0.0, 1.0, 5.0]);
        mesh.indices.extend([4, 5, 6]);
        let hit = FaceIndex::new(&mesh).nearest(&mesh, &down_at(0.2, 0.2));
        assert_eq!(hit, Some(SurfaceHit { face: None, depth: 995.0, is_inside: false }));
    }
}
