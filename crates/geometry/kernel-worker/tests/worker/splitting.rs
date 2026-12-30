//! Bodies that are cut in two.

use std::{collections::BTreeSet, f64::consts::PI};

use allsmith_doc_model::{
    AxisRef, BasePlane, BooleanOperation, FeatureId, FeatureKind, HoleDepth, HoleStyle,
    KeptHalves::{self, Back, Both, Front},
    PlaneRef,
};
use allsmith_kernel_proto::{BodyTopology, KernelError};

use crate::{
    checks::{assert_close, assert_part},
    part::{Part, first_body, near},
    shapes::{JOIN, add_block, block, extrude},
};

const HOLLOW: f64 = 1824.0;

/// A box of 10 x 20 x 30 mm that is open at the top, with walls of 1 mm.
fn hollow() -> (Part, FeatureId) {
    let (mut part, id) = block();
    let openings = vec![part.face_facing([0.0, 0.0, 1.0])];
    part.add(FeatureKind::Shell { openings, thickness: 1.0, outward: false });
    assert_close(part.volume(), HOLLOW);
    (part, id)
}

fn splitting(body: FeatureId, plane: PlaneRef, keep: KeptHalves) -> FeatureKind {
    FeatureKind::SplitBody { body: first_body(body), plane, keep }
}

fn names(body: &BodyTopology) -> BTreeSet<String> {
    body.faces.iter().map(|face| face.reference.name.clone()).collect()
}

/// The plane looks to +X, so the front is the half with the larger X.
const ACROSS: PlaneRef = PlaneRef::Yz { offset: 4.0 };
const IN_FRONT: f64 = 6.0 * 20.0 * 30.0 - 5.0 * 18.0 * 29.0;

#[test]
fn t_worker_25_the_halves_add_up_and_the_one_in_front_stays_what_it_was() {
    let (mut part, id) = hollow();
    let before = names(&part.topology().bodies[0]);
    let split = part.add(splitting(id, ACROSS, Both));
    assert_part(&part, 2, HOLLOW);
    let bodies = part.topology().bodies;
    assert_eq!([bodies[0].body, bodies[1].body], [first_body(id), first_body(split)]);
    assert_close(bodies[0].volume, IN_FRONT);

    // The wall at the far side belongs to one half only.
    let of = |names: &BTreeSet<String>, half: &str| {
        let (cut, old): (Vec<_>, Vec<_>) =
            names.iter().cloned().partition(|name| name.starts_with(&format!("{split}/cut/")));
        assert_eq!(cut, [format!("{split}/cut/{half}")]);
        old
    };
    let (front, back) = (of(&names(&bodies[0]), "front"), of(&names(&bodies[1]), "back"));
    assert!(front.iter().all(|name| before.contains(name)), "{front:#?}");
    let prefix = format!("{split}/back/");
    let back: BTreeSet<_> = back.iter().map(|name| name.strip_prefix(&prefix).unwrap().to_owned()).collect();
    assert!(back.is_subset(&before), "{back:#?}");
    assert_eq!(&back | &front.into_iter().collect(), before);

    let together = FeatureKind::Boolean {
        target: first_body(id),
        tools: vec![first_body(split)],
        operation: BooleanOperation::Union,
    };
    part.add(together);
    assert_part(&part, 1, HOLLOW);
}

#[test]
fn t_worker_25_a_half_that_is_kept_alone_is_the_body() {
    for (keep, volume, cut, looks_to) in
        [(Front, IN_FRONT, "front", [-1.0, 0.0, 0.0]), (Back, HOLLOW - IN_FRONT, "back", [1.0, 0.0, 0.0])]
    {
        let (mut part, id) = hollow();
        let mut known = names(&part.topology().bodies[0]);
        let split = part.add(splitting(id, ACROSS, keep));
        assert_part(&part, 1, volume);
        let body = part.topology().bodies.remove(0);
        assert_eq!(body.body, first_body(id));
        let face = part.face(|face| face.reference.name == format!("{split}/cut/{cut}"));
        assert!(near(face.direction, looks_to) && (face.origin[0] - 4.0).abs() < 1e-9, "{face:?}");
        known.insert(face.reference.name);
        assert!(names(&body).is_subset(&known), "{:#?}", names(&body));
    }
}

#[test]
fn t_worker_25_the_cut_faces_can_be_worked_on() {
    let (mut part, id) = block();
    let split = part.add(splitting(id, PlaneRef::Xy { offset: 10.0 }, Both));
    assert_part(&part, 2, 6000.0);
    let edge = part.edge(|edge| near(edge.origin, [10.0, 10.0, 10.0]) && edge.reference.name.contains("/cut/front"));
    part.add(FeatureKind::Fillet { edges: vec![edge.reference], radius: 2.0 });
    assert_part(&part, 2, 6000.0 - (4.0 - PI) * 20.0);

    let cut = part.face(|face| face.reference.name == format!("{split}/cut/back")).reference;
    let outline = part.sketch(PlaneRef::on(cut), |draw| {
        draw.circle([0.0, 0.0], 1.0);
    });
    // Without a named body it is the newest, which is the half behind.
    part.add(extrude(outline, 5.0, JOIN));
    assert_part(&part, 2, 6000.0 - (4.0 - PI) * 20.0 + 5.0 * PI);
    let behind = part.topology().bodies.remove(1);
    assert_eq!(behind.body, first_body(split));
    assert_close(behind.volume, 2000.0 + 5.0 * PI);
}

#[test]
fn t_worker_25_a_slanted_plane_splits_too() {
    let (mut part, id) = block();
    let plane = PlaneRef::Turned { from: BasePlane::Xy {}, around: AxisRef::X, angle: 30.0, offset: 10.0 };
    part.add(splitting(id, plane, Both));
    assert_part(&part, 2, 6000.0);
    // The plane is 10 / cos 30° high at y = 0 and rises by tan 30°.
    let (steep, flat) = (30.0_f64.to_radians().tan(), 30.0_f64.to_radians().cos());
    assert_close(part.topology().bodies[1].volume, 10.0 * 20.0 * (10.0 / flat + 10.0 * steep));
}

#[test]
fn t_worker_25_a_hole_is_repeated_in_the_half_in_front() {
    let mut part = Part::new();
    let plate = add_block(&mut part, [0.0, 0.0], [100.0, 20.0], 5.0, allsmith_doc_model::BodyOperation::NewBody);
    let sketch = part.sketch(PlaneRef::Xy { offset: 5.0 }, |draw| {
        draw.point([60.0, 10.0]);
    });
    let (depth, style) = (HoleDepth::Through, HoleStyle::Simple);
    let hole = part.add(FeatureKind::Hole { sketch, diameter: 4.0, depth, style, thread: None, target: None });
    part.add(splitting(plate, PlaneRef::Yz { offset: 50.0 }, Both));
    let source = vec![hole];
    part.add(FeatureKind::LinearPattern { source, axis: AxisRef::X, spacing: 10.0, count: 3, second: None });
    assert_part(&part, 2, 10_000.0 - 3.0 * PI * 4.0 * 5.0);
    assert_close(part.topology().bodies[1].volume, 5000.0);
}

#[test]
fn t_worker_25_a_plane_beside_the_body_is_refused() {
    let (mut part, id) = hollow();
    for offset in [-1.0, 0.0, 10.0, 25.0] {
        for keep in [Both, Front, Back] {
            match part.try_add(splitting(id, PlaneRef::Yz { offset }, keep)) {
                Err(KernelError::Rejected { reason }) => assert_eq!(reason, "the plane does not go through the body"),
                other => panic!("{offset}: {other:?}"),
            }
        }
    }
    assert_part(&part, 1, HOLLOW);
}
