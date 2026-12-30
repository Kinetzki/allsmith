//! What is shown of a plate has to be what is said about it: a click finds a face or an edge by its place among those
//! that are shown.

use std::collections::HashMap;

use allsmith_doc_model::Point3;
use allsmith_kernel_proto::{BodyTopology, CurveKind, EdgeInfo, FaceInfo, SurfaceKind};
use allsmith_mesh_data::{IndexRange, Mesh};
use glam::DVec3;

use crate::samples::plates;

/// In millimetres. Arcs are shown in straight pieces that stay this close to them, and places are rounded a little.
const CLOSE: f64 = 0.005_1;

/// Calls `check` with what is shown and said of each sample.
fn for_each_plate(check: impl Fn(&str, &Mesh, &BodyTopology)) {
    for (name, bench) in plates() {
        let board = bench.solid();
        check(name, board.plate.solid.shape.mesh(), &board.plate.topology.bodies[0]);
    }
}

#[test]
fn every_face_is_shown_where_it_is_said_to_be() {
    for_each_plate(|plate, mesh, described| {
        assert_eq!(mesh.faces.len(), described.faces.len(), "{plate}");
        let arcs = described.edges.iter().filter(|edge| edge.curve == CurveKind::Circle);
        let around_arcs: f64 = arcs.map(|edge| edge.length).sum();
        for (shown, face) in mesh.faces.iter().zip(&described.faces) {
            let case = format!("{plate}: {}", face.reference.name);
            let area: f64 = triangles(mesh, *shown).map(|triangle| area_on(face, mesh, triangle, &case)).sum();
            let error = if face.surface == SurfaceKind::Plane { around_arcs * CLOSE + 0.01 } else { face.area * 0.03 };
            assert!((area - face.area).abs() < error, "{case} has {area} mm² and not {}", face.area);
        }
    });
}

/// The area of a triangle that has to lie on the face and to look outwards.
fn area_on(face: &FaceInfo, mesh: &Mesh, triangle: [u32; 3], case: &str) -> f64 {
    let (origin, direction) = (DVec3::from_array(face.origin), DVec3::from_array(face.direction));
    let [a, b, c] = triangle.map(|index| vertex(&mesh.positions, index));
    let across = (b - a).cross(c - a) / 2.0;
    for (index, corner) in triangle.into_iter().zip([a, b, c]) {
        let normal = vertex(&mesh.normals, index);
        assert!((normal.length() - 1.0).abs() < 1e-6 && across.dot(normal) > 0.0, "{case} looks towards {normal}");
        let from_origin = corner - origin;
        let distance = match face.radius {
            None => from_origin.dot(direction),
            Some(radius) => from_origin.reject_from(direction).length() - radius,
        };
        assert!(distance.abs() < CLOSE, "{case} is shown at {corner}, {distance} mm away");
        assert!(face.radius.is_some() || normal.distance(direction) < 1e-6, "{case} looks towards {normal}");
    }
    across.length()
}

#[test]
fn every_edge_is_shown_where_it_is_said_to_be() {
    for_each_plate(|plate, mesh, described| {
        assert_eq!(mesh.edges.len(), described.edges.len(), "{plate}");
        for (shown, edge) in mesh.edges.iter().zip(&described.edges) {
            let points: Vec<DVec3> =
                (shown.start..shown.start + shown.count).map(|index| vertex(&mesh.edge_positions, index)).collect();
            let case = format!("{plate}: {} is shown along {points:?}", edge.reference.name);
            assert!(joins(&points, edge), "{case}");
            let length: f64 = points.windows(2).map(|piece| piece[0].distance(piece[1])).sum();
            assert!(length < edge.length + CLOSE && length > 0.97 * edge.length - CLOSE, "{case}");
        }
    });
}

/// Whether the line leads from one end of the edge to the other.
fn joins(line: &[DVec3], edge: &EdgeInfo) -> bool {
    let is_at = |point: DVec3, place: Point3| point.distance(DVec3::from_array(place)) < CLOSE;
    let leads = |start, end| is_at(line[0], start) && is_at(line[line.len() - 1], end);
    leads(edge.start, edge.end) || leads(edge.end, edge.start)
}

/// Each side of a triangle is also one of the triangle beside it, which runs along it the other way.
#[test]
fn what_is_shown_has_no_gaps() {
    for_each_plate(|plate, mesh, _| assert!(is_closed(mesh), "{plate}"));
}

pub fn is_closed(mesh: &Mesh) -> bool {
    let place = |index: u32| [0, 1, 2].map(|axis| mesh.positions[index as usize * 3 + axis].to_bits());
    let mut open: HashMap<[[u32; 3]; 2], i32> = HashMap::new();
    for [a, b, c] in mesh.indices.as_chunks::<3>().0.iter().map(|triangle| triangle.map(place)) {
        for [from, to] in [[a, b], [b, c], [c, a]] {
            *open.entry([from, to]).or_default() += 1;
            *open.entry([to, from]).or_default() -= 1;
        }
    }
    open.values().all(|count| *count == 0)
}

pub fn triangles(mesh: &Mesh, face: IndexRange) -> impl Iterator<Item = [u32; 3]> {
    mesh.indices[face.start as usize..][..face.count as usize].as_chunks().0.iter().copied()
}

pub fn vertex(values: &[f32], index: u32) -> DVec3 {
    let start = index as usize * 3;
    DVec3::new(values[start].into(), values[start + 1].into(), values[start + 2].into())
}
