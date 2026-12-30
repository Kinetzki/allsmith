//! Features on top of features, where naming and history have the most to lose.

use std::f64::consts::PI;

use allsmith_doc_model::{AxisRef, BodyOperation, FeatureKind, PlaneRef, ShapeRef};
use allsmith_kernel_proto::{CurveKind, SurfaceKind};
use allsmith_shape_refs::{RefError, ResolvedShape, resolve_in};

use crate::{
    checks::{assert_close, assert_part, assert_sound, assert_sound_meshes},
    part::{GROUND, Part, near},
    shapes::{CUT, INTERSECT, JOIN, add_block, block, extrude},
};

const NEW: BodyOperation = BodyOperation::NewBody;

fn circle(part: &mut Part, plane: PlaneRef, center: [f64; 2], radius: f64) -> allsmith_doc_model::FeatureId {
    part.sketch(plane, |draw| {
        draw.circle(center, radius);
    })
}

#[test]
fn a_hole_can_be_rounded_and_the_rest_chamfered() {
    let (mut part, _) = block();
    let sketch = circle(&mut part, GROUND, [5.0, 10.0], 2.0);
    part.add(extrude(sketch, 30.0, CUT));
    let rim = part.edge(|edge| edge.curve == CurveKind::Circle && edge.origin[2] > 29.0).reference;
    part.add(FeatureKind::Fillet { edges: vec![rim], radius: 1.0 });
    // Pappus: the corner piece of 1 - pi/4 mm2 turns around the hole's axis.
    let piece = 1.0 - PI / 4.0;
    let first_moment = 0.5 - (PI / 4.0) * (1.0 - 4.0 / (3.0 * PI));
    let removed = PI * 4.0 * 30.0 + 2.0 * PI * (2.0 * piece + first_moment);
    assert_part(&part, 1, 6000.0 - removed);

    let is_top_side =
        |origin: [f64; 3], kind: CurveKind| kind == CurveKind::Line && near([0.0, 0.0, origin[2]], [0.0, 0.0, 30.0]);
    let edges: Vec<ShapeRef> = part.topology().bodies[0]
        .edges
        .iter()
        .filter(|edge| is_top_side(edge.origin, edge.curve))
        .map(|edge| edge.reference.clone())
        .collect();
    assert_eq!(edges.len(), 4);
    part.add(FeatureKind::Chamfer { edges, distance: 1.0, second: None });
    // Four prisms of half a square millimetre that share a pyramid of a third at each corner.
    assert_part(&part, 1, 6000.0 - removed - 0.5 * 60.0 + 4.0 / 3.0);
}

#[test]
fn a_rounded_block_can_be_hollowed_through_two_openings() {
    let (mut part, _) = block();
    let edges = vec![part.edge_at([10.0, 0.0, 15.0])];
    part.add(FeatureKind::Fillet { edges, radius: 3.0 });
    let openings = vec![part.face_facing([0.0, 0.0, 1.0]), part.face_facing([0.0, 0.0, -1.0])];
    part.add(FeatureKind::Shell { openings, thickness: 1.0, outward: false });
    let section = |x: f64, y: f64, radius: f64| x * y - (1.0 - PI / 4.0) * radius * radius;
    assert_part(&part, 1, 30.0 * (section(10.0, 20.0, 3.0) - section(8.0, 18.0, 2.0)));
}

#[test]
fn a_square_lofts_into_a_circle() {
    for ruled in [true, false] {
        let mut part = Part::new();
        let square = part.sketch(GROUND, |draw| {
            draw.rectangle([-5.0, -5.0], [5.0, 5.0]);
        });
        let round = circle(&mut part, PlaneRef::Xy { offset: 10.0 }, [0.0, 0.0], 5.0);
        part.add(FeatureKind::Loft { profiles: vec![square, round], ruled, operation: NEW });
        assert_sound(&part);
        assert!((PI * 250.0..1000.0).contains(&part.volume()), "{}", part.volume());
    }
}

/// One curve of a profile can lead to several sides, and a ruled loft has a side per pair of
/// profiles.
#[test]
fn every_side_of_a_loft_can_be_referenced() {
    let square = |part: &mut Part, offset: f64, half: f64| {
        part.sketch(PlaneRef::Xy { offset }, |draw| {
            draw.rectangle([-half, -half], [half, half]);
        })
    };
    for ruled in [true, false] {
        let mut part = Part::new();
        let round = circle(&mut part, GROUND, [0.0, 0.0], 5.0);
        let profiles = vec![round, square(&mut part, 10.0, 5.0)];
        part.add(FeatureKind::Loft { profiles, ruled, operation: NEW });
        assert_sound(&part);
    }

    let mut part = Part::new();
    let halves = [5.0, 3.0, 5.0, 3.0, 5.0];
    let profiles = (0..).zip(halves).map(|(index, half)| square(&mut part, 10.0 * f64::from(index), half)).collect();
    part.add(FeatureKind::Loft { profiles, ruled: true, operation: NEW });
    assert_part(&part, 1, 4.0 * 10.0 / 3.0 * (100.0 + 36.0 + 60.0));
    assert_eq!(part.topology().bodies[0].faces.len(), 4 * 4 + 2);

    let mut part = Part::new();
    let profiles = (0..).zip([5.0, 4.0, 5.0]).map(|(index, half)| square(&mut part, 10.0 * f64::from(index), half));
    let profiles = profiles.collect();
    part.add(FeatureKind::Loft { profiles, ruled: false, operation: NEW });
    assert_sound(&part);
    assert_eq!(part.topology().bodies[0].faces.len(), 4 + 2);
}

#[test]
fn a_round_profile_sweeps_around_a_sharp_corner() {
    let mut part = Part::new();
    let profile = circle(&mut part, GROUND, [0.0, 0.0], 1.0);
    let path = part.sketch(PlaneRef::Xz { offset: 0.0 }, |draw| {
        draw.line([0.0, 0.0], [0.0, 10.0]);
        draw.line([0.0, 10.0], [10.0, 10.0]);
    });
    part.add(FeatureKind::Sweep { profile, path, operation: NEW });
    // OCCT halves the edge between the legs, and nothing tells the halves apart.
    assert_close(part.volume(), PI * 20.0);
    assert_sound_meshes(&part);
}

#[test]
fn a_mirrored_body_can_be_trimmed() {
    let mut part = Part::new();
    let source = circle(&mut part, GROUND, [50.0, 0.0], 5.0);
    let source = part.add(extrude(source, 5.0, NEW));
    part.add(FeatureKind::Mirror { source: vec![source], plane: PlaneRef::Yz { offset: 0.0 } });
    let half = part.sketch(GROUND, |draw| {
        draw.rectangle([-60.0, -10.0], [-50.0, 10.0]);
    });
    part.add(extrude(half, 5.0, INTERSECT));
    let last = part.topology().bodies.pop().unwrap();
    assert_close(last.volume, PI * 25.0 * 5.0 / 2.0);
    assert_sound(&part);
}

/// The two long edges of a shaft with a flat have the same faces beside them and at their ends.
#[test]
fn both_edges_of_a_flat_can_be_referenced() {
    let shaft = |radius: f64, flat: f64| {
        let mut part = Part::new();
        let sketch = circle(&mut part, GROUND, [0.0, 0.0], radius);
        part.add(extrude(sketch, 40.0, NEW));
        let sketch = part.sketch(GROUND, |draw| {
            draw.rectangle([flat, -20.0], [20.0, 20.0]);
        });
        part.add(extrude(sketch, 40.0, CUT));
        part
    };
    let (saved, changed) = (shaft(5.0, 3.0), shaft(10.0, 6.0));
    assert_sound(&saved);
    for side in [1.0, -1.0] {
        let edge = saved.edge_at([3.0, 4.0 * side, 20.0]);
        let topology = changed.topology();
        let found = resolve_in(&edge, &topology);
        let Ok(ResolvedShape::Edge(found)) = found else { panic!("{found:?}") };
        assert!(near(found.origin, [6.0, 8.0 * side, 20.0]), "{found:?}");
    }
}

/// The rims above and below differ only in place, like the mouths of a cross hole.
#[test]
fn the_rims_of_a_turned_half_disc_are_ambiguous() {
    let mut part = Part::new();
    let sketch = part.sketch(PlaneRef::Xz { offset: 0.0 }, |draw| {
        draw.arc([20.0, 0.0], [20.0, -6.0], [20.0, 6.0]);
        draw.line([20.0, 6.0], [20.0, -6.0]);
    });
    part.add(FeatureKind::Revolve { sketch, axis: AxisRef::Z, angle: 360.0, operation: NEW });
    // Pappus: the half disc's centroid lies 4 r / (3 pi) beside its straight side.
    assert_close(part.volume(), PI * 18.0 * 2.0 * PI * (20.0 + 8.0 / PI));
    let topology = part.topology();
    for edge in &topology.bodies[0].edges {
        assert_eq!(resolve_in(&edge.reference, &topology).err(), Some(RefError::Ambiguous));
    }
}

/// Both ends of the cross hole have the same name and the same neighbours, so nothing but
/// their place tells them apart, and place is no reason to pick one.
#[test]
fn the_two_mouths_of_a_cross_hole_are_ambiguous() {
    let mut part = Part::new();
    let shaft = circle(&mut part, GROUND, [0.0, 0.0], 10.0);
    part.add(extrude(shaft, 40.0, NEW));
    let hole = circle(&mut part, PlaneRef::Yz { offset: -20.0 }, [0.0, 20.0], 3.0);
    part.add(extrude(hole, 40.0, CUT));
    let topology = part.topology();
    let mouths: Vec<&ShapeRef> = topology.bodies[0]
        .edges
        .iter()
        .filter(|edge| edge.curve == CurveKind::Other)
        .map(|edge| &edge.reference)
        .collect();
    assert!(mouths.len() >= 2);
    for mouth in mouths {
        assert_eq!(resolve_in(mouth, &topology).err(), Some(RefError::Ambiguous));
    }
    let wall = part.face(|face| face.surface == SurfaceKind::Cylinder && face.radius == Some(3.0));
    assert!(resolve_in(&wall.reference, &topology).is_ok());
}

#[test]
fn a_boss_on_a_boss_keeps_both_names() {
    let (mut part, first) = block();
    let mut names = vec![first];
    for radius in [4.0, 2.0] {
        let top = part.face(|face| face.reference.name == format!("{}/cap/end", names[names.len() - 1])).reference;
        let sketch = circle(&mut part, PlaneRef::on(top), [0.0, 0.0], radius);
        names.push(part.add(extrude(sketch, 5.0, JOIN)));
    }
    assert_part(&part, 1, 6000.0 + PI * 16.0 * 5.0 + PI * 4.0 * 5.0);
    for name in names {
        part.face(|face| face.reference.name == format!("{name}/cap/end"));
    }
}

#[test]
fn blocks_that_touch_at_an_edge_stay_usable() {
    let (mut part, _) = block();
    add_block(&mut part, [10.0, 20.0], [15.0, 25.0], 30.0, JOIN);
    assert_part(&part, 1, 6000.0 + 750.0);
    let shared = part.edge_at([10.0, 20.0, 15.0]);
    assert_eq!(shared.neighbors.len(), 8);
}
