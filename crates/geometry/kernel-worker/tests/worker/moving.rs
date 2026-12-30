//! Bodies that are moved as a whole.

use std::{collections::BTreeMap, f64::consts::PI};

use allsmith_doc_model::{AxisRef, BodyId, BodyMotion, FeatureId, FeatureKind, HoleDepth, HoleStyle, PlaneRef};
use allsmith_kernel_proto::{BodyTopology, KernelError};

use crate::{
    checks::{assert_close, assert_part, assert_sound},
    part::{Part, first_body, near},
    shapes::{NEW, add_block, block},
};

/// Where a motion takes a point.
type Place = fn([f64; 3]) -> [f64; 3];

fn moving(bodies: &[FeatureId], motion: BodyMotion, copies: u32) -> FeatureKind {
    FeatureKind::MoveBodies { bodies: bodies.iter().copied().map(first_body).collect(), motion, copies }
}

fn by(x: f64, y: f64, z: f64) -> BodyMotion {
    BodyMotion::Move { x, y, z }
}

/// Where the middle of each face is, by its name.
fn faces(body: &BodyTopology) -> BTreeMap<String, [f64; 3]> {
    body.faces.iter().map(|face| (face.reference.name.clone(), face.origin)).collect()
}

/// The faces have the names that `named` makes of the old ones, and lie where `to` takes them.
fn assert_moved(
    before: &BodyTopology,
    after: &BodyTopology,
    named: impl Fn(&str) -> String,
    to: impl Fn([f64; 3]) -> [f64; 3],
) {
    let (before, after) = (faces(before), faces(after));
    assert_eq!(after.len(), before.len());
    for (name, at) in before {
        let now = after[&named(&name)];
        assert!(near(now, to(at)), "{name} went from {at:?} to {now:?}");
    }
}

#[test]
fn t_worker_24_a_moved_body_keeps_its_id_and_the_names_of_its_faces() {
    let turn = |angle| BodyMotion::Turn { axis: AxisRef::Z, angle };
    let motions: [(BodyMotion, Place, f64); 5] = [
        (by(5.0, -3.0, 2.0), |[x, y, z]| [x + 5.0, y - 3.0, z + 2.0], 1.0),
        (turn(90.0), |[x, y, z]| [-y, x, z], 1.0),
        (turn(-90.0), |[x, y, z]| [y, -x, z], 1.0),
        (BodyMotion::Mirror { plane: PlaneRef::Yz { offset: 7.0 } }, |[x, y, z]| [14.0 - x, y, z], 1.0),
        (BodyMotion::Scale { factor: 2.0 }, |at| at.map(|along| 2.0 * along), 8.0),
    ];
    for (motion, to, growth) in motions {
        let (mut part, id) = block();
        let before = part.topology().bodies.remove(0);
        part.add(moving(&[id], motion, 0));
        assert_part(&part, 1, 6000.0 * growth);
        let after = part.topology().bodies.remove(0);
        assert_eq!(after.body, first_body(id));
        assert_moved(&before, &after, str::to_owned, to);
    }
}

#[test]
fn t_worker_24_a_body_mirrored_twice_is_as_before() {
    let (mut part, id) = block();
    let before = part.topology().bodies.remove(0);
    for _ in 0..2 {
        part.add(moving(&[id], BodyMotion::Mirror { plane: PlaneRef::Xz { offset: 7.0 } }, 0));
    }
    assert_part(&part, 1, 6000.0);
    assert_moved(&before, &part.topology().bodies[0], str::to_owned, |at| at);
}

#[test]
fn t_worker_24_the_smallest_and_largest_scale_lose_nothing() {
    for (first, second) in [(0.001, 1000.0), (1000.0, 0.001)] {
        let (mut part, id) = block();
        let before = part.topology().bodies.remove(0);
        part.add(moving(&[id], BodyMotion::Scale { factor: first }, 0));
        let volume = part.volume() / (6000.0 * first.powi(3));
        assert!((volume - 1.0).abs() < 1e-6, "{first}: {volume}");
        part.add(moving(&[id], BodyMotion::Scale { factor: second }, 0));
        assert_part(&part, 1, 6000.0);
        assert_moved(&before, &part.topology().bodies[0], str::to_owned, |at| at);
    }
}

#[test]
fn t_worker_24_copies_go_further_each_and_have_names_of_their_own() {
    let (mut part, id) = block();
    let before = part.topology().bodies.remove(0);
    let feature = part.add(moving(&[id], by(15.0, 0.0, 1.0), 3));
    assert_part(&part, 4, 4.0 * 6000.0);
    let [original, copies @ ..] = &part.topology().bodies[..] else { panic!("no body is left") };
    assert_eq!(original, &before);
    for (index, copy) in (0..).zip(copies) {
        assert_eq!(copy.body, BodyId { feature, index });
        let steps = f64::from(index + 1);
        let named = |name: &str| format!("{feature}/copy/{}/{name}", index + 1);
        assert_moved(&before, copy, named, |[x, y, z]| [x + 15.0 * steps, y, z + steps]);
    }

    // Around the corner at the origin, so the four of them meet there without overlapping.
    let (mut part, id) = block();
    let turn = BodyMotion::Turn { axis: AxisRef::Z, angle: 90.0 };
    part.add(moving(&[id], turn, 3));
    assert_part(&part, 4, 4.0 * 6000.0);
    let ends: Vec<_> = part.topology().bodies.iter().map(|body| [body.bounds_min, body.bounds_max]).collect();
    for (ends, expected) in ends.iter().zip([
        [[0.0, 0.0, 0.0], [10.0, 20.0, 30.0]],
        [[-20.0, 0.0, 0.0], [0.0, 10.0, 30.0]],
        [[-10.0, -20.0, 0.0], [0.0, 0.0, 30.0]],
        [[0.0, -10.0, 0.0], [20.0, 0.0, 30.0]],
    ]) {
        assert!(near(ends[0], expected[0]) && near(ends[1], expected[1]), "{ends:?}, expected {expected:?}");
    }
}

#[test]
fn t_worker_24_several_bodies_move_together_and_their_copies_can_be_told_apart() {
    let (mut part, first) = block();
    let second = add_block(&mut part, [0.0, 50.0], [5.0, 55.0], 5.0, NEW);
    let feature = part.add(moving(&[second, first], by(0.0, 0.0, 100.0), 2));
    assert_part(&part, 6, 3.0 * 6125.0);
    let volumes: BTreeMap<_, _> = part.topology().bodies.iter().map(|body| (body.body, body.volume)).collect();
    for (index, volume) in [(0, 125.0), (1, 125.0), (100, 6000.0), (101, 6000.0)] {
        assert_close(volumes[&BodyId { feature, index }], volume);
    }

    for motion in [BodyMotion::Mirror { plane: PlaneRef::Xy { offset: 0.0 } }, BodyMotion::Scale { factor: 0.5 }] {
        let (mut part, first) = block();
        let second = add_block(&mut part, [0.0, 50.0], [5.0, 55.0], 5.0, NEW);
        let growth = if matches!(motion, BodyMotion::Scale { .. }) { 0.125 } else { 1.0 };
        part.add(moving(&[first, second], motion, 1));
        assert_part(&part, 4, 6125.0 * (1.0 + growth));
    }
}

#[test]
fn t_worker_24_later_steps_find_an_edge_that_was_moved() {
    let (mut part, id) = block();
    let edge = part.edge_at([10.0, 0.0, 15.0]);
    part.add(moving(&[id], BodyMotion::Turn { axis: AxisRef::X, angle: 30.0 }, 0));
    part.add(moving(&[id], by(100.0, 0.0, 0.0), 0));
    part.add(FeatureKind::Fillet { edges: vec![edge.clone()], radius: 2.0 });
    assert_part(&part, 1, 6000.0 - (4.0 - PI) * 30.0);

    let mut mirrored = block().0;
    mirrored.add(moving(&[id], BodyMotion::Mirror { plane: PlaneRef::Xy { offset: 0.0 } }, 0));
    mirrored.add(FeatureKind::Fillet { edges: vec![edge], radius: 2.0 });
    assert_part(&mirrored, 1, 6000.0 - (4.0 - PI) * 30.0);
}

#[test]
fn t_worker_24_what_was_cut_from_a_moved_body_is_repeated_from_where_it_is_now() {
    let mut part = Part::new();
    let plate = add_block(&mut part, [0.0, 0.0], [100.0, 20.0], 5.0, NEW);
    let sketch = part.sketch(PlaneRef::Xy { offset: 5.0 }, |draw| {
        draw.point([10.0, 10.0]);
    });
    let (depth, style) = (HoleDepth::Through, HoleStyle::Simple);
    let hole = part.add(FeatureKind::Hole { sketch, diameter: 4.0, depth, style, thread: None, target: None });
    part.add(moving(&[plate], by(3.0, 50.0, 7.0), 0));
    let source = vec![hole];
    let row = part.add(FeatureKind::LinearPattern { source, axis: AxisRef::X, spacing: 20.0, count: 4, second: None });
    assert_part(&part, 1, 10_000.0 - 4.0 * PI * 4.0 * 5.0);
    let third = part.face(|face| face.reference.name.starts_with(&format!("{row}/copy/2/")));
    assert!(near(third.origin, [53.0, 60.0, 9.5]), "{third:?}");
}

#[test]
fn t_worker_24_motions_that_cannot_be_done_are_refused() {
    let (mut part, id) = block();
    let other = add_block(&mut part, [50.0, 0.0], [60.0, 10.0], 10.0, NEW);
    let joined = part.add(FeatureKind::Boolean {
        target: first_body(id),
        tools: vec![first_body(other)],
        operation: allsmith_doc_model::BooleanOperation::Union,
    });
    for (kind, expected) in [
        (moving(&[other], by(1.0, 0.0, 0.0), 0), "the target body does not exist at this point"),
        (moving(&[joined], by(1.0, 0.0, 0.0), 1), "the target body does not exist at this point"),
        (moving(&[id], BodyMotion::Scale { factor: 0.0 }, 0), "the factor must be above 0"),
        (moving(&[id], by(f64::NAN, 0.0, 0.0), 0), "the motion is not a number"),
        (moving(&[id], by(1.0, 0.0, 0.0), 101), "a body can have at most 100 copies"),
    ] {
        match part.try_add(kind.clone()) {
            Err(KernelError::Rejected { reason }) => assert_eq!(reason, expected, "{kind:?}"),
            other => panic!("{kind:?} gave {other:?}"),
        }
    }
    assert_close(part.volume(), 7000.0);
    assert_sound(&part);
}
