use allsmith_mesh_data::Mesh;
use glam::{DVec3, Vec3};

use super::{Bounds, Plane};

/// Few enough that a plane passes over most of a body, and enough that the boxes take little memory.
const TRIANGLES: usize = 16;

/// A box around every so many triangles of a mesh in a row. A mesh lists the triangles of a face one after another, so
/// the boxes are small. They are made in one go through the mesh, much faster than a hierarchy.
pub(crate) struct Runs(Vec<Bounds>);

impl Runs {
    pub fn new(mesh: &Mesh) -> Self {
        let around = |run: &[u32]| {
            let nothing = (Vec3::INFINITY, Vec3::NEG_INFINITY);
            let points = run.iter().map(|vertex| point(mesh, *vertex));
            let (min, max) = points.fold(nothing, |(min, max), point| (min.min(point), max.max(point)));
            Bounds { min: min.as_dvec3(), max: max.as_dvec3() }
        };
        Self(mesh.indices.chunks(3 * TRIANGLES).map(around).collect())
    }

    /// The lines in which a plane goes through the triangles. `mesh` must be the one the boxes were made from, and
    /// `plane` in its space.
    pub fn crossings(&self, mesh: &Mesh, plane: Plane) -> impl Iterator<Item = [DVec3; 2]> {
        let runs = self.0.iter().zip(mesh.indices.chunks(3 * TRIANGLES));
        let triangles = runs.filter(move |(bounds, _)| plane.meets(bounds)).flat_map(|(_, run)| run.as_chunks::<3>().0);
        triangles.filter_map(move |triangle| plane.line_in(triangle.map(|vertex| point(mesh, vertex).as_dvec3())))
    }
}

fn point(mesh: &Mesh, vertex: u32) -> Vec3 {
    Vec3::from_slice(&mesh.positions[vertex as usize * 3..])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A square of 40 by 40 cells with waves in it.
    fn waves() -> Mesh {
        let mut mesh = Mesh::default();
        for (row, column) in (0..=40u32).flat_map(|row| (0..=40u32).map(move |column| (row, column))) {
            let (x, y) = (column as f32, row as f32);
            mesh.positions.extend([x, y, (x * 0.7).sin() + (y * 0.4).cos()]);
        }
        for (row, column) in (0..40).flat_map(|row| (0..40).map(move |column| (row, column))) {
            let corner = row * 41 + column;
            mesh.indices.extend([0, 1, 42, 0, 42, 41].map(|step| corner + step));
        }
        mesh
    }

    #[test]
    fn a_plane_meets_the_same_triangles_as_without_the_boxes() {
        let mesh = waves();
        let boxes = Runs::new(&mesh);
        for (normal, distance, is_met) in [
            (DVec3::X, 12.3, true),
            (DVec3::Z, 0.4, true),
            (DVec3::new(1.0, -2.0, 0.5), -7.0, true),
            (DVec3::Y, 41.0, false),
        ] {
            let plane = Plane::new(normal, distance).unwrap();
            let line = |triangle: &[u32; 3]| plane.line_in(triangle.map(|vertex| point(&mesh, vertex).as_dvec3()));
            let all: Vec<_> = mesh.indices.as_chunks().0.iter().filter_map(line).collect();
            assert_eq!(!all.is_empty(), is_met, "{normal}");
            assert!(boxes.crossings(&mesh, plane).eq(all), "{normal}");
        }
    }
}
