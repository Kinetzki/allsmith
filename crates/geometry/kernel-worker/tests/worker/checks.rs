//! What must hold for every part, whatever built it.

use std::collections::HashMap;

use allsmith_doc_model::ShapeRef;
use allsmith_kernel_proto::BodyMesh;
use allsmith_shape_refs::resolve;

use crate::part::Part;

pub fn assert_close(value: f64, expected: f64) {
    assert!((value - expected).abs() <= 1e-6 * expected.abs().max(1.0), "{value}, expected {expected}");
}

/// Checks the part's volume and body count, and everything `assert_sound` does.
pub fn assert_part(part: &Part, bodies: usize, volume: f64) {
    assert_eq!(part.topology().bodies.len(), bodies);
    assert_close(part.volume(), volume);
    assert_sound(part);
}

/// Names lead to a feature and each reference finds just its own shape. The meshes are sound.
pub fn assert_sound(part: &Part) {
    let topology = part.topology();
    let faces: Vec<&ShapeRef> = topology.bodies.iter().flat_map(|b| &b.faces).map(|face| &face.reference).collect();
    let edges: Vec<&ShapeRef> = topology.bodies.iter().flat_map(|b| &b.edges).map(|edge| &edge.reference).collect();
    for references in [&faces, &edges] {
        for (index, reference) in references.iter().enumerate() {
            assert!(!reference.features().is_empty(), "{reference:?}");
            assert_eq!(resolve(reference, references), Ok(index), "{reference:?}");
        }
    }
    assert_sound_meshes(part);
}

/// Every body's mesh is closed, faces outwards and holds the body's volume.
pub fn assert_sound_meshes(part: &Part) {
    let topology = part.topology();
    for (body, mesh) in topology.bodies.iter().zip(part.meshes(0.01, 5.0)) {
        assert_eq!(body.body, mesh.body);
        assert_eq!((body.faces.len(), body.edges.len()), (mesh.mesh.faces.len(), mesh.mesh.edges.len()));
        assert_watertight(&mesh);
        let volume = signed_volume(&mesh);
        assert!((volume - body.volume).abs() < 0.01 * body.volume, "mesh {volume}, body {}", body.volume);
    }
}

type Corner = [i64; 3];

/// Corners by position, because faces do not share vertices.
fn corners(mesh: &BodyMesh) -> Vec<[Corner; 3]> {
    let at = |index: u32| {
        let from = index as usize * 3;
        let place = |i: usize| (f64::from(mesh.mesh.positions[from + i]) * 1e3).round() as i64;
        [place(0), place(1), place(2)]
    };
    mesh.mesh.indices.as_chunks().0.iter().map(|ids: &[u32; 3]| ids.map(at)).collect()
}

/// In a closed mesh every side of a triangle is walked once in each direction.
pub fn assert_watertight(mesh: &BodyMesh) {
    let mut balance: HashMap<(Corner, Corner), i32> = HashMap::new();
    for [a, b, c] in corners(mesh) {
        for (from, to) in [(a, b), (b, c), (c, a)] {
            *balance.entry((from, to)).or_default() += 1;
            *balance.entry((to, from)).or_default() -= 1;
        }
    }
    let open = balance.iter().filter(|(_, count)| **count != 0).count();
    assert_eq!(open, 0, "{open} triangle sides are open");
}

pub fn signed_volume(mesh: &BodyMesh) -> f64 {
    let at = |index: u32| {
        let from = index as usize * 3;
        glam::Vec3::from_slice(&mesh.mesh.positions[from..from + 3]).as_dvec3()
    };
    let part = |ids: &[u32; 3]| at(ids[0]).dot(at(ids[1]).cross(at(ids[2]))) / 6.0;
    mesh.mesh.indices.as_chunks().0.iter().map(part).sum()
}
