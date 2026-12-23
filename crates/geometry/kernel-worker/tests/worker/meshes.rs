use allsmith_doc_model::{AxisRef, BodyOperation, FeatureKind, PlaneRef};
use allsmith_kernel_proto::{KernelError, KernelRequest, SurfaceKind, Tolerance};
use glam::DVec3;

use crate::{
    checks::{assert_sound, assert_watertight, signed_volume},
    part::{GROUND, Part},
    shapes::{CUT, block, extrude},
};

fn cylinder() -> Part {
    let mut part = Part::new();
    let sketch = part.sketch(GROUND, |draw| {
        draw.circle([0.0, 0.0], 5.0);
    });
    part.add(extrude(sketch, 10.0, BodyOperation::NewBody));
    part
}

fn sphere() -> Part {
    let mut part = Part::new();
    let sketch = part.sketch(PlaneRef::Xz { offset: 0.0 }, |draw| {
        draw.arc([0.0, 0.0], [0.0, -5.0], [0.0, 5.0]);
        draw.line([0.0, 5.0], [0.0, -5.0]);
    });
    part.add(FeatureKind::Revolve { sketch, axis: AxisRef::Z, angle: 360.0, operation: BodyOperation::NewBody });
    part
}

/// A block with a hole, so some walls face into the body's middle.
fn drilled() -> Part {
    let (mut part, _) = block();
    let sketch = part.sketch(GROUND, |draw| {
        draw.circle([5.0, 10.0], 3.0);
    });
    part.add(extrude(sketch, 30.0, CUT));
    part
}

#[test]
fn t_worker_04_meshes_are_closed_and_every_triangle_belongs_to_a_face() {
    for part in [block().0, cylinder(), sphere(), drilled()] {
        assert_sound(&part);
        for body in part.meshes(0.1, 15.0) {
            let mesh = &body.mesh;
            assert_watertight(&body);
            assert!(signed_volume(&body) > 0.0);
            assert_eq!(mesh.normals.len(), mesh.positions.len());
            let mut next = 0;
            for face in &mesh.faces {
                assert!(face.start == next && face.count > 0 && face.count.is_multiple_of(3), "{:?}", mesh.faces);
                next += face.count;
            }
            assert_eq!(next as usize, mesh.indices.len());
        }
    }
}

/// Faces and edges of the mesh must be those of the topology with the same number, so the
/// mesh is compared with the surfaces the topology describes.
#[test]
fn t_worker_04_mesh_faces_are_in_topology_order_and_normals_point_out() {
    for part in [block().0, cylinder(), sphere(), drilled()] {
        let (body, mesh) = (&part.topology().bodies[0], &part.meshes(0.01, 5.0)[0].mesh);
        let vector = |values: &[f32], index: u32| {
            glam::Vec3::from_slice(&values[index as usize * 3..index as usize * 3 + 3]).as_dvec3()
        };
        for (face, range) in body.faces.iter().zip(&mesh.faces) {
            let (origin, direction) = (DVec3::from_array(face.origin), DVec3::from_array(face.direction));
            let indices = &mesh.indices[range.start as usize..(range.start + range.count) as usize];
            for ids in indices.as_chunks::<3>().0 {
                let corners = ids.map(|index| vector(&mesh.positions, index));
                let winding = (corners[1] - corners[0]).cross(corners[2] - corners[0]).normalize();
                for (corner, index) in corners.iter().zip(ids) {
                    let normal = vector(&mesh.normals, *index);
                    assert!((normal.length() - 1.0).abs() < 1e-5);
                    assert!(normal.dot(winding) > 0.9, "{normal} on {corners:?} turned like {winding}");
                    let from = *corner - origin;
                    let (distance, expected) = match face.surface {
                        SurfaceKind::Plane => (from.dot(direction), 0.0),
                        SurfaceKind::Sphere => (from.length(), face.radius.unwrap()),
                        _ => ((from - direction * from.dot(direction)).length(), face.radius.unwrap()),
                    };
                    assert!((distance - expected).abs() < 1e-4, "{distance} from {face:?}");
                    if face.surface == SurfaceKind::Plane {
                        assert!(normal.dot(direction) > 0.999);
                    }
                }
            }
        }
        for (edge, range) in body.edges.iter().zip(&mesh.edges) {
            let points: Vec<DVec3> =
                (range.start..range.start + range.count).map(|index| vector(&mesh.edge_positions, index)).collect();
            let length: f64 = points.windows(2).map(|pair| pair[0].distance(pair[1])).sum();
            assert!((length - edge.length).abs() < 0.01 * edge.length, "{length} for {edge:?}");
            let ends = [DVec3::from_array(edge.start), DVec3::from_array(edge.end)];
            let (first, last) = (points[0], points[points.len() - 1]);
            let meets = |a: DVec3, b: DVec3| a.distance(b) < 1e-4;
            assert!(
                (meets(first, ends[0]) && meets(last, ends[1])) || (meets(first, ends[1]) && meets(last, ends[0])),
                "{first} {last} for {edge:?}"
            );
        }
    }
}

#[test]
fn a_finer_tolerance_gives_more_triangles_and_nonsense_is_refused() {
    let part = cylinder();
    let triangles = |linear: f64, angular: f64| part.meshes(linear, angular)[0].mesh.indices.len() / 3;
    let coarse = triangles(1.0, 30.0);
    assert!(triangles(0.001, 2.0) > 4 * coarse);
    // An earlier fine mesh must not leak into a later coarse one.
    assert_eq!(triangles(1.0, 30.0), coarse);
    for (linear, angular) in [(0.0, 15.0), (0.1, -1.0), (f64::NAN, 15.0)] {
        let request =
            KernelRequest::Tessellate { state: part.state.unwrap(), tolerance: Tolerance { linear, angular } };
        assert!(matches!(part.kernel.call(request), Err(KernelError::Rejected { .. })));
    }
}
