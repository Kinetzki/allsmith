//! Where extrusions end.

use std::f64::consts::PI;

use allsmith_doc_model::{
    AxisRef, BodyOperation,
    ExtrudeDirection::{self, Normal, Reverse, Symmetric},
    ExtrudeEnd, FeatureId, FeatureKind, PlaneRef, ShapeRef,
};
use allsmith_kernel_proto::KernelError;
use uuid::Uuid;

use crate::{
    checks::{assert_close, assert_part},
    part::{GROUND, Part, first_body, near},
    shapes::{CUT, INTERSECT, JOIN, add_block, extrude},
};

const NEW: BodyOperation = BodyOperation::NewBody;

/// 30 x 20 mm. Left of x = 10 it is 10 mm high, and higher on the right.
fn stair(height: f64) -> Part {
    let mut part = Part::new();
    add_block(&mut part, [0.0, 0.0], [30.0, 20.0], 10.0, NEW);
    add_block(&mut part, [10.0, 0.0], [30.0, 20.0], height, JOIN);
    part
}

fn upper_step(part: &Part, height: f64) -> ShapeRef {
    part.face(|face| near(face.origin, [20.0, 10.0, height])).reference
}

/// Behind y = 0. Its top rises from 10 mm at x = 0 to 20 mm at x = 20.
fn wedge() -> (Part, ShapeRef) {
    let mut part = Part::new();
    let sketch = part.sketch(PlaneRef::Xz { offset: 0.0 }, |draw| {
        draw.polygon(&[[0.0, 0.0], [20.0, 0.0], [20.0, 20.0], [0.0, 10.0]]);
    });
    part.add(extrude(sketch, 10.0, NEW));
    let slope = part.face(|face| face.direction[0] < -0.1 && face.direction[2] > 0.1).reference;
    (part, slope)
}

fn at_height(part: &mut Part, height: f64, from: [f64; 2], to: [f64; 2]) -> FeatureId {
    part.sketch(PlaneRef::Xy { offset: height }, |draw| {
        draw.rectangle(from, to);
    })
}

fn ending(sketch: FeatureId, until: ExtrudeEnd, direction: ExtrudeDirection, operation: BodyOperation) -> FeatureKind {
    FeatureKind::Extrude { sketch, distance: 0.0, direction, until: Some(until), other_side: None, operation }
}

fn at(face: &ShapeRef, offset: f64) -> ExtrudeEnd {
    ExtrudeEnd::Face { face: face.clone(), offset }
}

#[test]
fn t_worker_22_a_cut_goes_through_all() {
    for height in [25.0, 80.0] {
        for (start, direction, floor) in [
            (0.0, Normal, 0.0),
            (0.0, Symmetric, 0.0),
            (5.0, Normal, 5.0),
            (5.0, Symmetric, 0.0),
            (100.0, Reverse, 0.0),
        ] {
            let mut part = stair(height);
            let before = part.volume();
            let sketch = at_height(&mut part, start, [6.0, 4.0], [14.0, 8.0]);
            part.add(ending(sketch, ExtrudeEnd::ThroughAll, direction, CUT));
            // Half of it goes through each step.
            assert_part(&part, 1, before - 16.0 * (10.0 - floor + height - floor));
        }
    }
    let mut part = stair(25.0);
    let sketch = at_height(&mut part, -5.0, [6.0, 4.0], [14.0, 8.0]);
    part.add(ending(sketch, ExtrudeEnd::ThroughAll, Normal, INTERSECT));
    assert_part(&part, 1, 16.0 * 35.0);
}

#[test]
fn t_worker_22_a_cut_reaches_its_body_through_another_one() {
    let mut part = Part::new();
    let low = add_block(&mut part, [0.0, 0.0], [10.0, 20.0], 30.0, NEW);
    let above = at_height(&mut part, 100.0, [0.0, 0.0], [10.0, 20.0]);
    part.add(extrude(above, 5.0, NEW));
    let slot = at_height(&mut part, -50.0, [2.0, 2.0], [4.0, 5.0]);
    part.add(ending(slot, ExtrudeEnd::ThroughAll, Normal, CUT));
    let volumes = |part: &Part| part.topology().bodies.iter().map(|body| body.volume.round()).collect::<Vec<_>>();
    assert_eq!(volumes(&part), [6000.0, 1000.0 - 6.0 * 5.0]);

    let other = at_height(&mut part, 120.0, [6.0, 2.0], [8.0, 5.0]);
    let target = Some(first_body(low));
    part.add(ending(other, ExtrudeEnd::ThroughAll, Reverse, BodyOperation::Cut { target }));
    assert_eq!(volumes(&part), [6000.0 - 6.0 * 30.0, 970.0]);
}

#[test]
fn t_worker_22_a_cut_through_all_still_does_when_it_is_turned() {
    let mut part = Part::new();
    let plate = part.sketch(GROUND, |draw| {
        draw.rectangle([-10.0, -100.0], [10.0, 100.0]);
    });
    part.add(FeatureKind::Extrude {
        sketch: plate,
        distance: 20.0,
        direction: Symmetric,
        until: None,
        other_side: None,
        operation: NEW,
    });
    let round = part.sketch(GROUND, |draw| {
        draw.circle([0.0, 0.0], 2.0);
    });
    let source = part.add(ending(round, ExtrudeEnd::ThroughAll, Symmetric, CUT));
    part.add(FeatureKind::CircularPattern { source: vec![source], axis: AxisRef::X, angle: 90.0, count: 2 });
    // Two round holes that cross share 16/3 of their cubed radius.
    assert_close(part.volume(), 80_000.0 - PI * 4.0 * 220.0 + 16.0 / 3.0 * 8.0);
}

#[test]
fn t_worker_22_an_extrusion_ends_at_a_face_and_follows_it() {
    let face = upper_step(&stair(25.0), 25.0);
    for height in [25.0, 40.0] {
        for offset in [0.0, -5.0, 3.0] {
            let end = height + offset;
            let mut part = stair(height);
            let before = part.volume();
            let sketch = at_height(&mut part, 0.0, [2.0, 4.0], [8.0, 10.0]);
            let post = part.add(ending(sketch, at(&face, offset), Normal, JOIN));
            assert_part(&part, 1, before + 36.0 * (end - 10.0));
            let top = part.face(|face| face.reference.name == format!("{post}/cap/end"));
            assert!(near(top.origin, [5.0, 7.0, end]), "{top:?}");
        }

        // Coming from above, past the face is further down.
        for offset in [0.0, 5.0, -5.0] {
            let mut part = stair(height);
            let before = part.volume();
            let sketch = at_height(&mut part, 60.0, [12.0, 4.0], [18.0, 10.0]);
            part.add(ending(sketch, at(&face, offset), Reverse, NEW));
            assert_part(&part, 2, before + 36.0 * (60.0 - height + offset));
            assert_close(part.topology().bodies[1].bounds_min[2], height - offset);
        }
    }
}

#[test]
fn t_worker_22_an_extrusion_ends_at_a_slanted_face() {
    let (_, slope) = wedge();
    // A millimetre square to the slope is this much along the post.
    let steep = 1.25_f64.sqrt();
    for (offset, direction, height, length) in [
        (0.0, Normal, 0.0, 13.0),
        (2.0, Normal, 0.0, 13.0 + 2.0 * steep),
        (-2.0, Normal, 5.0, 8.0 - 2.0 * steep),
        (0.0, Reverse, 50.0, 37.0),
        (2.0, Reverse, 50.0, 37.0 + 2.0 * steep),
    ] {
        let (mut part, _) = wedge();
        let sketch = at_height(&mut part, height, [4.0, 5.0], [8.0, 9.0]);
        let post = part.add(ending(sketch, at(&slope, offset), direction, NEW));
        assert_part(&part, 2, 3000.0 + 16.0 * length);
        let names: Vec<String> =
            part.topology().bodies[1].faces.iter().map(|face| face.reference.name.clone()).collect();
        let count = |role: &str| names.iter().filter(|name| name.starts_with(&format!("{post}/{role}"))).count();
        assert_eq!((names.len(), count("cap/start"), count("cap/end"), count("side/")), (6, 1, 1, 4), "{names:?}");
        let end = part.face(|face| face.reference.name == format!("{post}/cap/end")).direction;
        let looks = if direction == Reverse { 1.0 } else { -1.0 };
        assert!(near(end, [0.5 * looks / steep, 0.0, -looks / steep]), "{end:?}");
    }
}

#[test]
fn t_worker_22_every_outline_of_a_sketch_ends_there() {
    let (mut part, slope) = wedge();
    let sketch = part.sketch(GROUND, |draw| {
        draw.circle([10.0, 8.0], 3.0);
        draw.circle([10.0, 8.0], 1.0);
        draw.rectangle([0.0, 20.0], [2.0, 21.0]);
    });
    part.add(ending(sketch, at(&slope, 0.0), Normal, NEW));
    assert_part(&part, 2, 3000.0 + PI * 8.0 * 15.0 + 2.0 * 10.5);
}

#[test]
fn t_worker_22_a_second_side_has_its_own_distance() {
    for (direction, low, high) in [(Normal, -3.0, 5.0), (Reverse, -5.0, 3.0)] {
        let mut part = Part::new();
        let sketch = at_height(&mut part, 0.0, [0.0, 0.0], [4.0, 5.0]);
        let kind = FeatureKind::Extrude {
            sketch,
            distance: 5.0,
            direction,
            until: None,
            other_side: Some(3.0),
            operation: NEW,
        };
        let feature = part.add(kind);
        assert_part(&part, 1, 20.0 * 8.0);
        let body = part.topology().bodies.remove(0);
        assert!(near(body.bounds_min, [0.0, 0.0, low]) && near(body.bounds_max, [4.0, 5.0, high]), "{body:?}");
        let end = part.face(|face| face.reference.name == format!("{feature}/cap/end"));
        assert_close(end.origin[2], if direction == Normal { high } else { low });
    }
}

#[test]
fn t_worker_22_ends_that_cannot_be_reached_are_refused() {
    let reason = |part: &mut Part, kind| match part.try_add(kind) {
        Err(KernelError::Rejected { reason }) => reason,
        other => panic!("{other:?}"),
    };
    let through = |sketch, operation| ending(sketch, ExtrudeEnd::ThroughAll, Normal, operation);
    let mut empty = Part::new();
    let sketch = at_height(&mut empty, 0.0, [0.0, 0.0], [5.0, 5.0]);
    assert_eq!(reason(&mut empty, through(sketch, CUT)), "there is no body to change yet");

    let (mut part, slope) = wedge();
    let round = part.sketch(GROUND, |draw| {
        draw.circle([10.0, 40.0], 3.0);
    });
    let pin = part.add(extrude(round, 100.0, NEW));
    let (wall, tip) = (
        part.face(|face| face.radius.is_some()).reference,
        part.face(|face| face.reference.name == format!("{pin}/cap/end")).reference,
    );
    let side = part.face(|face| near(face.origin, [20.0, -5.0, 10.0])).reference;
    let [ground, inside, above] =
        [0.0, 15.0, 120.0].map(|height| at_height(&mut part, height, [2.0, 5.0], [18.0, 9.0]));
    let not_in_front = "the face does not lie in front of the whole sketch in this direction";
    for (kind, expected) in [
        (through(ground, CUT), "the cut does not touch the body"),
        (ending(ground, at(&wall, 0.0), Normal, NEW), "an extrusion can only end at a flat face"),
        (ending(ground, at(&side, 0.0), Normal, NEW), "the face lies along the extrusion, which never reaches it"),
        (ending(ground, at(&slope, 0.0), Reverse, NEW), not_in_front),
        (ending(inside, at(&slope, 0.0), Normal, NEW), not_in_front),
        (ending(above, at(&tip, 0.0), Normal, NEW), not_in_front),
        (ending(ground, at(&tip, -100.0), Normal, NEW), not_in_front),
        (ending(ground, at(&tip, f64::NAN), Normal, NEW), "the distance past the face is not a number"),
    ] {
        assert_eq!(reason(&mut part, kind.clone()), expected, "{kind:?}");
    }

    let gone = ShapeRef { name: format!("{}/cap/end", FeatureId(Uuid::from_u128(77))), neighbors: vec![], ..tip };
    let lost = part.try_add(ending(ground, at(&gone, 0.0), Normal, NEW));
    assert_eq!(lost, Err(KernelError::RefLost { reference: gone }));
}
