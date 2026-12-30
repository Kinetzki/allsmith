//! Planes that hang on faces, edges and axes.

use allsmith_doc_model::{AxisRef, BasePlane, BodyOperation, FeatureKind, PlaneRef, ShapeRef};
use allsmith_kernel_proto::{KernelError, SketchPlane};

use crate::{
    checks::assert_part,
    part::{GROUND, Part, near},
    shapes::{JOIN, add_block, block, extrude},
};

const X: [f64; 3] = [1.0, 0.0, 0.0];
const Y: [f64; 3] = [0.0, 1.0, 0.0];
const Z: [f64; 3] = [0.0, 0.0, 1.0];

/// Origin, x direction and normal of a sketch on this plane.
fn placed(part: &mut Part, plane: PlaneRef) -> [[f64; 3]; 3] {
    part.sketch(plane, |_| ());
    let SketchPlane { origin, x_direction, normal } = part.plane.unwrap();
    [origin, x_direction, normal]
}

#[track_caller]
fn assert_placed(part: &mut Part, plane: &PlaneRef, expected: [[f64; 3]; 3]) {
    let found = placed(part, plane.clone());
    let fits = found.iter().zip(expected).all(|(found, expected)| near(*found, expected));
    assert!(fits, "{plane:?} lies at {found:?} instead of {expected:?}");
}

fn refused(part: &mut Part, plane: PlaneRef) -> String {
    let sketch = allsmith_doc_model::Sketch { plane, entities: vec![], constraints: vec![] };
    match part.try_add(FeatureKind::Sketch { sketch }) {
        Err(KernelError::Rejected { reason }) => reason,
        other => panic!("{other:?}"),
    }
}

fn middle(first: &ShapeRef, second: &ShapeRef, offset: f64) -> PlaneRef {
    PlaneRef::Middle { first: first.clone(), second: second.clone(), offset }
}

fn turned(from: BasePlane, around: &AxisRef, angle: f64, offset: f64) -> PlaneRef {
    PlaneRef::Turned { from, around: around.clone(), angle, offset }
}

/// The axis along an edge, and 1 or -1 for the way it runs.
fn hinge(part: &Part, middle: [f64; 3]) -> (AxisRef, f64) {
    let edge = part.edge(|edge| near(edge.origin, middle));
    (AxisRef::Edge { edge: edge.reference }, edge.direction.iter().sum())
}

#[test]
fn t_worker_21_a_plane_lies_at_a_distance_from_a_face() {
    let (mut part, _) = block();
    let (top, side) = (part.face_facing(Z), part.face_facing(X));
    let on = |face: &ShapeRef, offset| PlaneRef::Face { face: face.clone(), offset };
    for (plane, expected) in [
        (on(&top, 0.0), [[5.0, 10.0, 30.0], X, Z]),
        (on(&top, 4.0), [[5.0, 10.0, 34.0], X, Z]),
        (on(&top, -12.0), [[5.0, 10.0, 18.0], X, Z]),
        (on(&side, 2.5), [[12.5, 10.0, 15.0], Y, X]),
    ] {
        assert_placed(&mut part, &plane, expected);
    }
}

#[test]
fn t_worker_21_a_plane_lies_midway_between_two_faces() {
    let (mut part, _) = block();
    let (top, bottom) = (part.face_facing(Z), part.face_facing([0.0, 0.0, -1.0]));
    for (first, second, offset, height) in
        [(&top, &bottom, 0.0, 15.0), (&bottom, &top, 0.0, 15.0), (&top, &bottom, 3.0, 18.0), (&bottom, &top, 3.0, 12.0)]
    {
        let [_, x_direction, normal] = placed(&mut part, PlaneRef::on(first.clone()));
        assert_placed(&mut part, &middle(first, second, offset), [[5.0, 10.0, height], x_direction, normal]);
    }

    // Both faces of a step look the same way.
    add_block(&mut part, [10.0, 0.0], [20.0, 20.0], 12.0, JOIN);
    let step = part.face(|face| near(face.origin, [15.0, 10.0, 12.0])).reference;
    assert_placed(&mut part, &middle(&top, &step, 0.0), [[5.0, 10.0, 21.0], X, Z]);
}

#[test]
fn t_worker_21_a_plane_turns_around_an_edge() {
    let (mut part, _) = block();
    let top = || BasePlane::Face { face: block().0.face_facing(Z) };
    let (around, way) = hinge(&part, [10.0, 10.0, 30.0]);
    let slope = 0.75_f64.sqrt();
    for (from, angle, offset, expected) in [
        (top(), 0.0, 0.0, [[5.0, 10.0, 30.0], X, Z]),
        (top(), 30.0, 0.0, [[10.0 - 5.0 * slope, 10.0, 32.5], [slope, 0.0, -0.5], [0.5, 0.0, slope]]),
        (top(), 90.0, 0.0, [[10.0, 10.0, 35.0], [0.0, 0.0, -1.0], X]),
        (top(), -90.0, 0.0, [[10.0, 10.0, 25.0], Z, [-1.0, 0.0, 0.0]]),
        (top(), 90.0, 2.0, [[12.0, 10.0, 35.0], [0.0, 0.0, -1.0], X]),
        // Moved up to the edge first.
        (BasePlane::Xy {}, 90.0, 0.0, [[10.0, 0.0, 40.0], [0.0, 0.0, -1.0], X]),
    ] {
        assert_placed(&mut part, &turned(from, &around, way * angle, offset), expected);
    }

    let (upright, way) = hinge(&part, [10.0, 0.0, 15.0]);
    assert_placed(&mut part, &turned(BasePlane::Xy {}, &upright, way * 90.0, 0.0), [[10.0, -10.0, 0.0], Y, Z]);
}

#[test]
fn t_worker_21_a_plane_turns_around_an_axis() {
    let mut part = Part::new();
    let down = [0.0, -1.0, 0.0];
    for (from, around, angle, offset, expected) in [
        (BasePlane::Xy {}, AxisRef::Z, 90.0, 0.0, [[0.0; 3], Y, Z]),
        (BasePlane::Xy {}, AxisRef::X, 90.0, 0.0, [[0.0; 3], X, down]),
        (BasePlane::Xz {}, AxisRef::X, -90.0, 0.0, [[0.0; 3], X, Z]),
        (BasePlane::Yz {}, AxisRef::Z, -90.0, 2.0, [[0.0, -2.0, 0.0], X, down]),
    ] {
        assert_placed(&mut part, &turned(from, &around, angle, offset), expected);
    }

    let mut line = None;
    let sketch = part.sketch(GROUND, |draw| line = Some(draw.axis([0.0, 5.0], [10.0, 5.0])));
    let around = AxisRef::SketchLine { sketch, line: line.unwrap() };
    assert_placed(&mut part, &turned(BasePlane::Xy {}, &around, 90.0, 0.0), [[0.0, 5.0, -5.0], X, down]);
}

#[test]
fn t_worker_21_what_is_drawn_there_is_built_there() {
    let bar = |plane: PlaneRef| {
        let (mut part, _) = block();
        let sketch = part.sketch(plane, |draw| {
            draw.rectangle([0.0, 0.0], [2.0, 4.0]);
        });
        part.add(extrude(sketch, 1.0, BodyOperation::NewBody));
        assert_part(&part, 2, 6000.0 + 8.0);
        let bar = part.topology().bodies.remove(1);
        [bar.bounds_min, bar.bounds_max]
    };
    let part = block().0;
    let (top, side) = (part.face_facing(Z), part.face_facing(X));
    let (around, way) = hinge(&part, [10.0, 10.0, 30.0]);
    for (plane, [low, high]) in [
        (PlaneRef::Face { face: top.clone(), offset: 4.0 }, [[5.0, 10.0, 34.0], [7.0, 14.0, 35.0]]),
        (middle(&side, &part.face_facing([-1.0, 0.0, 0.0]), 0.0), [[5.0, 10.0, 15.0], [6.0, 12.0, 19.0]]),
        (turned(BasePlane::Face { face: top }, &around, way * 90.0, 0.0), [[10.0, 10.0, 33.0], [11.0, 14.0, 35.0]]),
    ] {
        let [min, max] = bar(plane.clone());
        assert!(near(min, low) && near(max, high), "{plane:?}: {min:?} to {max:?}");
    }
}

#[test]
fn t_worker_21_a_boss_is_mirrored_to_the_other_face() {
    let (mut part, _) = block();
    let sides = [X, [-1.0, 0.0, 0.0]].map(|direction| part.face_facing(direction));
    let sketch = part.sketch(PlaneRef::on(sides[0].clone()), |draw| {
        draw.rectangle([0.0, 0.0], [2.0, 4.0]);
    });
    let source = part.add(extrude(sketch, 1.0, JOIN));
    part.add(FeatureKind::Mirror { source: vec![source], plane: middle(&sides[0], &sides[1], 0.0) });
    assert_part(&part, 1, 6000.0 + 2.0 * 8.0);
    assert!(near(part.topology().bodies[0].bounds_min, [-1.0, 0.0, 0.0]));
}

#[test]
fn t_worker_21_planes_that_cannot_be_are_refused() {
    let (mut part, _) = block();
    let (top, side) = (part.face_facing(Z), part.face_facing(X));
    let sketch = part.sketch(GROUND, |draw| {
        draw.circle([40.0, 0.0], 5.0);
    });
    part.add(extrude(sketch, 10.0, BodyOperation::NewBody));
    let round = part.face(|face| face.radius.is_some()).reference;
    let no_number = f64::NAN;
    for (plane, reason) in [
        (middle(&top, &side, 0.0), "the two faces are not parallel, so no plane lies midway between them"),
        (middle(&top, &round, 0.0), "a plane needs a flat face"),
        (PlaneRef::Face { face: round, offset: 1.0 }, "a plane needs a flat face"),
        (PlaneRef::Face { face: top, offset: no_number }, "the plane's offset is not a number"),
        (turned(BasePlane::Xy {}, &AxisRef::X, no_number, 0.0), "the plane's angle is not a number"),
    ] {
        assert_eq!(refused(&mut part, plane), reason);
    }

    let gone = ShapeRef { name: side.name.replace("/side/", "/side/0"), neighbors: vec![], ..side };
    let sketch =
        allsmith_doc_model::Sketch { plane: PlaneRef::on(gone.clone()), entities: vec![], constraints: vec![] };
    assert_eq!(part.try_add(FeatureKind::Sketch { sketch }), Err(KernelError::RefLost { reference: gone }));
}
