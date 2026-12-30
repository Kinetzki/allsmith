//! Steps that are repeated together, and bodies that are moved or split.

use allsmith_doc_model::{
    AxisRef, BodyId, BodyMotion, FeatureId, FeatureKind, KeptHalves, Part, PlaneRef, ShapeKind, ShapeRef,
};
use allsmith_kernel_proto::KernelError;
use allsmith_rebuilder::{FailureCode, FeatureStatus};
use serde_json::json;

use crate::common::*;

fn first_body(feature: FeatureId) -> BodyId {
    BodyId { feature, index: 0 }
}

fn up(z: f64) -> BodyMotion {
    BodyMotion::Move { x: 0.0, y: 0.0, z }
}

/// Boxes at heights of 0, 20 and 40 mm, and a row that repeats them all once.
fn row_of_three() -> (Part, [FeatureId; 3], FeatureId) {
    let boxes = [0.0, 20.0, 40.0].map(|offset| cube(offset, [10.0, 10.0, 5.0]));
    let ids = boxes.each_ref().map(|[_, solid]| solid.id);
    let source = ids.to_vec();
    let row = FeatureKind::LinearPattern { source, axis: AxisRef::X, spacing: 30.0, count: 2, second: None };
    let row = feature(row);
    let row_id = row.id;
    (part(boxes.into_iter().flatten().chain([row])), ids, row_id)
}

#[test]
fn t_rebuild_22_a_pattern_needs_each_of_its_steps() {
    let rig = Rig::new();
    let (original, boxes, row) = row_of_three();
    let before = rig.build(&original);
    assert_eq!(heights(&before), [5.0, 25.0, 45.0, 5.0, 25.0, 45.0]);

    let mut higher = original.clone();
    set_distance(&mut higher.features[3], 8.0);
    let (built, _) = rig.edit(&higher, &before, boxes[1]);
    assert_eq!(heights(&built.unwrap()), [5.0, 28.0, 45.0, 5.0, 28.0, 45.0]);

    let mut without = original.clone();
    without.features.retain(|step| step.id != boxes[1]);
    let built = rig.rebuild(&without, Some(&before), None).unwrap();
    let failure = &built.failures[&row];
    assert_eq!((failure.code, &failure.details), (FailureCode::RefLost, &json!({ "missing_feature": boxes[1] })));
    assert_eq!(heights(&built), [5.0, 45.0]);

    let mut off = original.clone();
    off.features[3].off = true;
    let built = rig.edit_all(&off, &before, &[]).0.unwrap();
    assert_eq!(built.statuses[&row], FeatureStatus::Off { because_of: boxes[1] });

    rig.kernel.fail(boxes[1], KernelError::Rejected { reason: "too thin".into() });
    assert_eq!(rig.build(&original).statuses[&row], FeatureStatus::Skipped { blocked_by: boxes[1] });
}

#[test]
fn t_rebuild_22_moved_bodies_and_their_copies_follow_what_is_changed_before_them() {
    let rig = Rig::new();
    let [outline, block] = cube(0.0, [30.0, 20.0, 10.0]);
    let bodies = vec![first_body(block.id)];
    let lifted = feature(FeatureKind::MoveBodies { bodies: bodies.clone(), motion: up(5.0), copies: 0 });
    let stack = feature(FeatureKind::MoveBodies { bodies, motion: up(20.0), copies: 2 });
    let name = format!("{}/copy/2/({}/cap/end)", stack.id, block.id);
    let top = ShapeRef { kind: ShapeKind::Face, name, neighbors: vec![] };
    let on_top = sketch(PlaneRef::on(top), 5.0, 5.0);
    let tower = extrude(on_top.id, 3.0, Default::default());
    let ids = [&block, &lifted, &stack, &on_top, &tower].map(|step| step.id);
    let [block_id, lifted_id, stack_id, on_top_id, tower_id] = ids;
    let original = part([outline, block, lifted, stack, on_top, tower]);
    let before = rig.build(&original);
    assert_eq!(heights(&before), [15.0, 35.0, 55.0, 58.0]);

    let mut higher = original.clone();
    set_distance(&mut higher.features[1], 12.0);
    let (built, sent) = rig.edit(&higher, &before, block_id);
    assert_eq!((heights(&built.unwrap()), sent), (vec![17.0, 37.0, 57.0, 60.0], ids.to_vec()));

    let mut without = original.clone();
    without.features.retain(|step| step.id != block_id);
    let built = rig.rebuild(&without, Some(&before), None).unwrap();
    for step in [lifted_id, stack_id] {
        assert_eq!(built.failures[&step].details, json!({ "missing_feature": block_id }));
    }
    for step in [on_top_id, tower_id] {
        assert_eq!(built.statuses[&step], FeatureStatus::Skipped { blocked_by: stack_id });
    }

    // The copies name the body and not the step that has moved it.
    let mut unmoved = original.clone();
    unmoved.features[2].off = true;
    let built = rig.edit_all(&unmoved, &before, &[]).0.unwrap();
    assert_eq!(heights(&built), [10.0, 30.0, 50.0, 53.0]);
}

#[test]
fn t_rebuild_22_a_body_that_is_no_longer_split_keeps_back_only_what_uses_the_other_half() {
    let rig = Rig::new();
    let [outline, block] = cube(0.0, [30.0, 20.0, 10.0]);
    let (plane, keep) = (PlaneRef::Xy { offset: 4.0 }, KeptHalves::Both);
    let halves = feature(FeatureKind::SplitBody { body: first_body(block.id), plane, keep });
    let lowered = |body| feature(FeatureKind::MoveBodies { bodies: vec![body], motion: up(-10.0), copies: 0 });
    let (front, back) = (lowered(first_body(block.id)), lowered(first_body(halves.id)));
    let [block_id, halves_id, front_id, back_id] = [&block, &halves, &front, &back].map(|step| step.id);
    let original = part([outline, block, halves, front, back]);
    let before = rig.build(&original);
    assert_eq!(heights(&before), [0.0, -6.0]);

    let mut flat = original.clone();
    set_distance(&mut flat.features[1], 3.0);
    let built = rig.edit(&flat, &before, block_id).0.unwrap();
    let failure = &built.failures[&halves_id];
    let expected = (FailureCode::BuildFailed, "the plane does not go through the body");
    assert_eq!((failure.code, failure.message.as_str()), expected);
    assert_eq!(built.statuses[&back_id], FeatureStatus::Skipped { blocked_by: halves_id });
    assert!(is_ok(&built, front_id));
    assert_eq!(heights(&built), [-7.0]);

    let again = rig.edit(&original, &built, block_id).0.unwrap();
    assert_eq!((heights(&again), again.failures.len()), (vec![0.0, -6.0], 0));

    let mut without = original.clone();
    without.features.retain(|step| step.id != block_id);
    let built = rig.rebuild(&without, Some(&before), None).unwrap();
    assert_eq!(built.failures[&halves_id].details, json!({ "missing_feature": block_id }));
}
