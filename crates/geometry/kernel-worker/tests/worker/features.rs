use std::{collections::BTreeSet, f64::consts::PI};

use allsmith_doc_model::{
    AxisRef, BodyOperation, BooleanOperation, ExtrudeDirection, FeatureId, FeatureKind, PlaneRef,
};
use allsmith_kernel_proto::{CurveKind, SurfaceKind};

use crate::{
    checks::{assert_close, assert_part},
    part::{GROUND, Part, first_body, near},
    shapes::{CUT, INTERSECT, JOIN, add_block, block, extrude},
};

const NEW: BodyOperation = BodyOperation::NewBody;

#[test]
fn t_worker_01_an_extruded_rectangle_is_a_block() {
    let (part, feature) = block();
    assert_part(&part, 1, 6000.0);
    let topology = part.topology();
    let body = &topology.bodies[0];
    assert_eq!(body.body, first_body(feature));
    assert_eq!((body.faces.len(), body.edges.len()), (6, 12));
    assert_close(body.area, 2.0 * (200.0 + 300.0 + 600.0));
    assert!(near(body.bounds_min, [0.0; 3]) && near(body.bounds_max, [10.0, 20.0, 30.0]), "{body:?}");

    let top = part.face(|face| near(face.direction, [0.0, 0.0, 1.0]));
    assert_eq!((top.surface, top.reference.name), (SurfaceKind::Plane, format!("{feature}/cap/end")));
    assert!(near(top.origin, [5.0, 10.0, 30.0]) && near(top.x_direction, [1.0, 0.0, 0.0]));
    assert_eq!(top.reference.neighbors.len(), 4);
    let edge = part.edge(|edge| near(edge.origin, [10.0, 0.0, 15.0]));
    assert_eq!((edge.curve, edge.radius), (CurveKind::Line, None));
    assert_close(edge.length, 30.0);
    assert!(near(edge.direction, [0.0, 0.0, 1.0]) && near(edge.start, [10.0, 0.0, 0.0]));
}

#[test]
fn t_worker_01_extrusion_goes_where_its_direction_says() {
    let cases = [
        (ExtrudeDirection::Normal, 0.0, 8.0),
        (ExtrudeDirection::Reverse, -8.0, 0.0),
        (ExtrudeDirection::Symmetric, -4.0, 4.0),
    ];
    for (direction, low, high) in cases {
        let mut part = Part::new();
        let sketch = part.sketch(GROUND, |draw| {
            draw.rectangle([0.0, 0.0], [2.0, 3.0]);
        });
        part.add(FeatureKind::Extrude {
            sketch,
            distance: 8.0,
            direction,
            until: None,
            other_side: None,
            operation: NEW,
        });
        assert_part(&part, 1, 48.0);
        let body = &part.topology().bodies[0];
        assert!(near([body.bounds_min[2], body.bounds_max[2], 0.0], [low, high, 0.0]), "{direction:?}: {body:?}");
    }
}

#[test]
fn t_worker_01_loops_inside_a_loop_are_holes_and_islands() {
    let mut part = Part::new();
    let sketch = part.sketch(GROUND, |draw| {
        draw.circle([0.0, 0.0], 2.0);
        draw.rectangle([-10.0, -10.0], [10.0, 10.0]);
        draw.circle([0.0, 0.0], 5.0);
        draw.rectangle([20.0, 0.0], [21.0, 1.0]);
    });
    part.add(extrude(sketch, 3.0, NEW));
    assert_part(&part, 1, 3.0 * (400.0 - PI * 25.0 + PI * 4.0 + 1.0));
}

#[test]
fn t_worker_01_sketch_planes_face_the_way_their_axes_say() {
    let cases = [
        (PlaneRef::Xy { offset: 5.0 }, [1.0, 2.0, 6.0]),
        (PlaneRef::Xz { offset: 5.0 }, [1.0, -6.0, 2.0]),
        (PlaneRef::Yz { offset: 5.0 }, [6.0, 1.0, 2.0]),
    ];
    for (plane, far_corner) in cases {
        let mut part = Part::new();
        let sketch = part.sketch(plane, |draw| {
            draw.rectangle([0.0, 0.0], [1.0, 2.0]);
        });
        part.add(extrude(sketch, 1.0, NEW));
        assert_part(&part, 1, 2.0);
        let body = &part.topology().bodies[0];
        let corner = |low: f64, high: f64, want: f64| if want < 0.0 { low } else { high };
        let reached = [0, 1, 2].map(|i| corner(body.bounds_min[i], body.bounds_max[i], far_corner[i]));
        assert!(near(reached, far_corner), "{reached:?}");
    }
}

/// The 5 mm hole runs along X, where the block is 10 mm thick.
#[test]
fn a_through_hole_in_a_block_leaves_the_computed_volume_and_area() {
    let (mut part, _) = block();
    let sketch = part.sketch(PlaneRef::Yz { offset: 0.0 }, |draw| {
        draw.circle([10.0, 15.0], 5.0);
    });
    let hole = part.add(extrude(sketch, 10.0, CUT));
    assert_part(&part, 1, 6000.0 - PI * 25.0 * 10.0);
    let body = &part.topology().bodies[0];
    assert_close(body.area, 2200.0 - 2.0 * PI * 25.0 + 2.0 * PI * 5.0 * 10.0);
    assert_eq!((body.faces.len(), body.edges.len()), (7, 14));

    let wall = part.face(|face| face.surface == SurfaceKind::Cylinder);
    assert!(wall.reference.name.starts_with(&format!("{hole}/side/")), "{wall:?}");
    assert_eq!(wall.radius, Some(5.0));
    assert!(near(wall.origin, [5.0, 10.0, 15.0]) && near(wall.direction, [1.0, 0.0, 0.0]), "{wall:?}");
    let rim = part.edge(|edge| edge.curve == CurveKind::Circle && edge.origin[0] < 1.0);
    assert!(near(rim.origin, [0.0, 10.0, 15.0]) && rim.radius == Some(5.0), "{rim:?}");
}

#[test]
fn t_worker_02_revolve() {
    for (angle, share) in [(360.0, 1.0), (90.0, 0.25)] {
        let mut part = Part::new();
        let mut axis = None;
        let sketch = part.sketch(PlaneRef::Xz { offset: 0.0 }, |draw| {
            draw.rectangle([5.0, 0.0], [10.0, 3.0]);
            axis = Some(draw.axis([0.0, 0.0], [0.0, 1.0]));
        });
        let line = AxisRef::SketchLine { sketch, line: axis.unwrap() };
        for axis in [AxisRef::Z, line] {
            part.add(FeatureKind::Revolve { sketch, axis, angle, operation: NEW });
        }
        assert_eq!(part.topology().bodies.len(), 2);
        assert_close(part.volume(), 2.0 * PI * (100.0 - 25.0) * 3.0 * share);
    }
}

#[test]
fn t_worker_02_a_half_disc_revolves_into_a_sphere() {
    let mut part = Part::new();
    let sketch = part.sketch(PlaneRef::Xz { offset: 0.0 }, |draw| {
        draw.arc([0.0, 0.0], [0.0, -6.0], [0.0, 6.0]);
        draw.line([0.0, 6.0], [0.0, -6.0]);
    });
    part.add(FeatureKind::Revolve { sketch, axis: AxisRef::Z, angle: 360.0, operation: NEW });
    assert_part(&part, 1, 4.0 / 3.0 * PI * 216.0);
    let face = part.face(|_| true);
    assert_eq!((face.surface, face.radius), (SurfaceKind::Sphere, Some(6.0)));
}

#[test]
fn t_worker_02_sweep() {
    let mut part = Part::new();
    let profile = part.sketch(GROUND, |draw| {
        draw.rectangle([-1.0, -1.0], [1.0, 1.0]);
    });
    // Drawn from the far end on purpose: the path starts where the profile is.
    let path = part.sketch(PlaneRef::Xz { offset: 0.0 }, |draw| {
        draw.line([15.0, 15.0], [5.0, 15.0]);
        draw.arc([5.0, 10.0], [5.0, 15.0], [0.0, 10.0]);
        draw.line([0.0, 10.0], [0.0, 0.0]);
    });
    let sweep = part.add(FeatureKind::Sweep { profile, path, operation: NEW });
    assert_part(&part, 1, 4.0 * (10.0 + 5.0 * PI / 2.0 + 10.0));
    let start = part.face(|face| face.reference.name == format!("{sweep}/cap/start"));
    assert!(near(start.origin, [0.0; 3]) && near(start.direction, [0.0, 0.0, -1.0]), "{start:?}");
}

#[test]
fn t_worker_02_a_hollow_profile_sweeps_into_a_tube() {
    let mut part = Part::new();
    let profile = part.sketch(GROUND, |draw| {
        draw.circle([0.0, 0.0], 3.0);
        draw.circle([0.0, 0.0], 2.0);
    });
    let path = part.sketch(PlaneRef::Xz { offset: 0.0 }, |draw| {
        draw.line([0.0, 0.0], [0.0, 10.0]);
    });
    part.add(FeatureKind::Sweep { profile, path, operation: NEW });
    assert_part(&part, 1, PI * (9.0 - 4.0) * 10.0);
}

fn assert_bounds(part: &Part, low: [f64; 3], high: [f64; 3]) {
    let body = &part.topology().bodies[0];
    let reaches = |found: [f64; 3], wanted: [f64; 3]| found.iter().zip(wanted).all(|(a, b)| (a - b).abs() < 1e-5);
    assert!(
        reaches(body.bounds_min, low) && reaches(body.bounds_max, high),
        "{:?} {:?}",
        body.bounds_min,
        body.bounds_max
    );
}

/// The profile stands beside the ring's first curve, in the middle of a turn. The ring passes
/// its plane once more on the far side.
#[test]
fn t_worker_02_a_closed_path_starts_where_it_passes_the_profile() {
    let mut part = Part::new();
    let profile = part.sketch(PlaneRef::Xz { offset: 0.0 }, |draw| {
        draw.rectangle([48.0, -2.0], [52.0, 2.0]);
    });
    let path = part.sketch(GROUND, |draw| {
        draw.line([-30.0, -20.0], [30.0, -20.0]);
        draw.arc([30.0, 0.0], [30.0, -20.0], [30.0, 20.0]);
        draw.line([30.0, 20.0], [-30.0, 20.0]);
        draw.arc([-30.0, 0.0], [-30.0, 20.0], [-30.0, -20.0]);
    });
    part.add(FeatureKind::Sweep { profile, path, operation: NEW });
    assert_part(&part, 1, 16.0 * (120.0 + 40.0 * PI));
    assert_bounds(&part, [-52.0, -22.0, -2.0], [52.0, 22.0, 2.0]);
    assert_eq!(part.topology().bodies[0].faces.len(), 4 * 4, "the first turn is not cut in two");
}

/// At the corner where the profile stands, one side of the frame runs within its plane, so the
/// path has to leave along the other.
#[test]
fn t_worker_02_a_closed_path_can_start_at_a_corner() {
    let corners = [[0.0, 0.0], [40.0, 0.0], [40.0, 30.0], [0.0, 30.0]];
    for first in 0..4 {
        let mut part = Part::new();
        let profile = part.sketch(PlaneRef::Xz { offset: 0.0 }, |draw| {
            draw.rectangle([-2.0, -2.0], [2.0, 2.0]);
        });
        let path = part.sketch(GROUND, |draw| {
            draw.polygon(&[0, 1, 2, 3].map(|i| corners[(first + i) % 4]));
        });
        part.add(FeatureKind::Sweep { profile, path, operation: NEW });
        assert_part(&part, 1, 4.0 * (44.0 * 34.0 - 36.0 * 26.0));
        assert_bounds(&part, [-2.0; 3], [42.0, 32.0, 2.0]);
    }
}

/// The path is drawn from a corner, but the profile stands in the middle of its last side.
#[test]
fn t_worker_02_a_hollow_profile_sweeps_into_a_frame() {
    let mut part = Part::new();
    let profile = part.sketch(PlaneRef::Xz { offset: 0.0 }, |draw| {
        draw.rectangle([-2.0, -2.0], [2.0, 2.0]);
        draw.rectangle([-1.0, -1.0], [1.0, 1.0]);
    });
    let path = part.sketch(GROUND, |draw| {
        draw.rectangle([0.0, -15.0], [40.0, 15.0]);
    });
    part.add(FeatureKind::Sweep { profile, path, operation: NEW });
    assert_part(&part, 1, (16.0 - 4.0) * 140.0);
    assert_bounds(&part, [-2.0, -17.0, -2.0], [42.0, 17.0, 2.0]);
}

#[test]
fn t_worker_02_a_circle_is_a_path_wherever_the_profile_stands() {
    for (plane, middle) in [(PlaneRef::Xz { offset: 0.0 }, -30.0), (PlaneRef::Yz { offset: 10.0 }, 40.0)] {
        let mut part = Part::new();
        let profile = part.sketch(plane, |draw| {
            draw.rectangle([middle - 2.0, -2.0], [middle + 2.0, 2.0]);
        });
        let path = part.sketch(GROUND, |draw| {
            draw.circle([10.0, 0.0], 40.0);
        });
        part.add(FeatureKind::Sweep { profile, path, operation: NEW });
        assert_part(&part, 1, 16.0 * 80.0 * PI);
        assert_bounds(&part, [-32.0, -42.0, -2.0], [52.0, 42.0, 2.0]);
    }
}

#[test]
fn t_worker_02_loft() {
    let mut part = Part::new();
    let square = |part: &mut Part, offset: f64, half: f64| {
        part.sketch(PlaneRef::Xy { offset }, |draw| {
            draw.rectangle([-half, -half], [half, half]);
        })
    };
    let profiles = vec![square(&mut part, 0.0, 5.0), square(&mut part, 10.0, 3.0)];
    part.add(FeatureKind::Loft { profiles, ruled: true, operation: NEW });
    assert_part(&part, 1, 10.0 / 3.0 * (100.0 + 36.0 + 60.0));
}

#[test]
fn t_worker_02_a_smooth_loft_passes_through_every_profile() {
    let mut part = Part::new();
    let profiles = [(0.0, 5.0), (10.0, 5.0), (20.0, 5.0)].map(|(offset, radius)| {
        part.sketch(PlaneRef::Xy { offset }, |draw| {
            draw.circle([0.0, 0.0], radius);
        })
    });
    part.add(FeatureKind::Loft { profiles: profiles.to_vec(), ruled: false, operation: NEW });
    assert_eq!(part.topology().bodies.len(), 1);
    let expected = PI * 25.0 * 20.0;
    assert!((part.volume() - expected).abs() < 1e-3 * expected, "{}", part.volume());
}

#[test]
fn t_worker_02_join_cut_and_intersect_change_the_newest_body() {
    // The second block overlaps the first by 5 x 20 x 10 mm.
    for (operation, volume) in [(JOIN, 6000.0 + 1000.0), (CUT, 6000.0 - 1000.0), (INTERSECT, 1000.0)] {
        let (mut part, first) = block();
        add_block(&mut part, [5.0, 0.0], [15.0, 20.0], 10.0, operation);
        assert_part(&part, 1, volume);
        assert_eq!(part.topology().bodies[0].body, first_body(first));
    }
}

/// The walls of both blocks lie in one plane. Each keeps one face with its own name, however
/// many pieces the overlap makes.
#[test]
fn flush_faces_stay_apart_but_are_not_cut_up() {
    let (mut part, first) = block();
    let second = add_block(&mut part, [5.0, 0.0], [15.0, 20.0], 10.0, JOIN);
    let faces = part.topology().bodies.remove(0).faces;
    let names: BTreeSet<&str> = faces.iter().map(|face| face.reference.name.as_str()).collect();
    assert_eq!((faces.len(), names.len()), (11, 11), "{names:#?}");
    let count = |feature: FeatureId| names.iter().filter(|name| name.starts_with(&feature.to_string())).count();
    assert_eq!((count(first), count(second)), (6, 5));
}

#[test]
fn t_worker_02_boolean_uses_up_its_tools() {
    for (operation, volume) in
        [(BooleanOperation::Union, 7000.0), (BooleanOperation::Cut, 5000.0), (BooleanOperation::Intersect, 1000.0)]
    {
        let (mut part, first) = block();
        let second = add_block(&mut part, [5.0, 0.0], [15.0, 20.0], 10.0, NEW);
        assert_part(&part, 2, 8000.0);
        part.add(FeatureKind::Boolean { target: first_body(first), tools: vec![first_body(second)], operation });
        assert_part(&part, 1, volume);
        assert_eq!(part.topology().bodies[0].body, first_body(first));
    }
}

#[test]
fn an_operation_can_name_an_older_body() {
    let (mut part, first) = block();
    let second = add_block(&mut part, [50.0, 0.0], [60.0, 10.0], 10.0, NEW);
    let target = Some(first_body(first));
    add_block(&mut part, [0.0, 0.0], [10.0, 20.0], 10.0, BodyOperation::Cut { target });
    let volumes: Vec<_> = part.topology().bodies.iter().map(|body| (body.body, body.volume.round())).collect();
    assert_eq!(volumes, [(first_body(first), 4000.0), (first_body(second), 1000.0)]);
}

#[test]
fn a_sketch_on_a_face_is_centred_on_it_and_builds_outwards() {
    let (mut part, _) = block();
    let face = part.face_facing([1.0, 0.0, 0.0]);
    let sketch = part.sketch(PlaneRef::on(face), |draw| {
        draw.rectangle([-1.0, -2.0], [3.0, 2.0]);
    });
    part.add(extrude(sketch, 5.0, NEW));
    assert_part(&part, 2, 6000.0 + 16.0 * 5.0);
    // On a wall X runs level and Y points up.
    let boss = &part.topology().bodies[1];
    assert!(near(boss.bounds_min, [10.0, 9.0, 13.0]) && near(boss.bounds_max, [15.0, 13.0, 17.0]), "{boss:?}");
}
