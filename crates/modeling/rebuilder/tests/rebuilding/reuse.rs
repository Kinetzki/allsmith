//! What is built again, and what is not.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use allsmith_doc_model::{FeatureKind, PlaneRef};
use allsmith_kernel_proto::KernelError;
use allsmith_rebuilder::FailureCode;
use serde_json::json;

use crate::common::{Rig, cube, extrude, heights, ids, is_ok, part, set_distance, sketch, top};

#[test]
fn t_rebuild_01_only_the_changed_step_and_later_ones_are_built() {
    let rig = Rig::new();
    let original = part((0..25).flat_map(|at| cube(f64::from(at) * 20.0, [30.0, 20.0, 10.0])));
    let all = ids(&original);
    assert_eq!(all.len(), 50);
    let before = rig.build(&original);
    assert_eq!(rig.kernel.built(), all);
    for (name, k) in [("k first", 0), ("k in the middle", 25), ("k last", 49)] {
        let mut changed = original.clone();
        if let FeatureKind::Sketch { sketch } = &mut changed.features[k].kind {
            sketch.plane = PlaneRef::Xy { offset: 7.0 };
        } else {
            set_distance(&mut changed.features[k], 15.0);
        }
        let started = Instant::now();
        let (built, sent) = rig.edit(&changed, &before, all[k]);
        let elapsed = started.elapsed();
        let built = built.unwrap();
        assert_eq!(sent, all[k..], "{name}");
        assert_eq!(rig.kernel.calls(), 50 - k + 2, "{name}: besides builds, one topology and one mesh");
        assert!(elapsed < Duration::from_secs(1), "{name} took {elapsed:?}");
        assert_eq!(built.topology.bodies.len(), 25, "{name}");
        for id in &all[..k] {
            assert_eq!(built.states[id], before.states[id], "{name}");
        }
        for id in &all[k..] {
            assert_ne!(built.states[id], before.states[id], "{name}");
        }
    }
}

#[test]
fn nothing_changed_means_no_calls_at_all() {
    let rig = Rig::new();
    let part = part(cube(0.0, [30.0, 20.0, 10.0]));
    let before = rig.build(&part);
    rig.kernel.reset_counts();
    let again = rig.rebuild(&part, Some(&before), None).unwrap();
    assert_eq!(rig.kernel.calls(), 0);
    assert!(Arc::ptr_eq(&again.bodies, &before.bodies));
    let mut renamed = part.clone();
    renamed.features[1].name = "Plate".into();
    rig.rebuild(&renamed, Some(&before), None).unwrap();
    assert_eq!(rig.kernel.calls(), 0, "a name is not geometry");
}

#[test]
fn deleting_the_last_step_only_fetches_the_state_before_it() {
    let rig = Rig::new();
    let mut part = part([cube(0.0, [30.0, 20.0, 10.0]), cube(50.0, [30.0, 20.0, 10.0])].concat());
    let before = rig.build(&part);
    part.features.pop();
    rig.kernel.reset_counts();
    let built = rig.rebuild(&part, Some(&before), None).unwrap();
    assert_eq!((rig.kernel.built(), rig.kernel.calls()), (vec![], 2));
    assert_eq!(heights(&built), [10.0]);
}

#[test]
fn a_part_without_solids_has_no_geometry() {
    let rig = Rig::new();
    let empty = rig.build(&part([]));
    assert_eq!((empty.final_state, rig.kernel.calls()), (None, 0));
    let [sketch, _] = cube(0.0, [30.0, 20.0, 10.0]);
    let id = sketch.id;
    let built = rig.build(&part([sketch]));
    assert_eq!(built.final_state, None);
    assert!(built.bodies.is_empty() && is_ok(&built, id));
    assert_eq!(built.sketch_points[&id].len(), 4);
}

/// The face is gone from the finished part, so only the step itself knows where it was.
#[test]
fn a_sketch_keeps_its_place_when_later_steps_cover_its_face() {
    let rig = Rig::new();
    let [base, solid] = cube(0.0, [30.0, 20.0, 10.0]);
    let on_top = sketch(PlaneRef::Face { face: top(solid.id) }, 5.0, 5.0);
    let [covering, block] = cube(10.0, [30.0, 20.0, 4.0]);
    let id = on_top.id;
    let mut part = part([base, solid, on_top]);
    let alone = rig.build(&part);
    assert_eq!(alone.sketch_planes[&id].origin[2], 10.0);
    part.features.extend([covering, block]);
    let covered = rig.rebuild(&part, Some(&alone), None).unwrap();
    assert_eq!(covered.sketch_planes[&id], alone.sketch_planes[&id]);
    set_distance(&mut part.features[1], 12.0);
    let (raised, _) = rig.edit(&part, &covered, part.features[1].id);
    assert_eq!(raised.unwrap().sketch_planes[&id].origin[2], 12.0);
}

#[test]
fn t_rebuild_06_a_restarted_worker_gets_everything_from_the_first_step() {
    let rig = Rig::new();
    let original = part([cube(0.0, [30.0, 20.0, 10.0]), cube(50.0, [30.0, 20.0, 10.0])].concat());
    let all = ids(&original);
    let before = rig.build(&original);
    rig.kernel.restart();
    let mut changed = original.clone();
    set_distance(&mut changed.features[3], 12.0);
    let (built, sent) = rig.edit(&changed, &before, all[3]);
    let built = built.unwrap();
    // The edited step is tried, found to lack its input, and sent again after the first three.
    assert_eq!(sent, [all[3], all[0], all[1], all[2], all[3]]);
    assert_eq!(heights(&built), [10.0, 62.0]);
    assert!(built.failures.is_empty());

    rig.kernel.restart();
    rig.rebuilder.restore(&changed, &built, built.final_state.as_slice()).unwrap();
    let third = extrude(all[2], 1.0, Default::default());
    changed.features.push(third.clone());
    let (extended, sent) = rig.edit(&changed, &built, third.id);
    assert_eq!((heights(&extended.unwrap()), sent), (vec![10.0, 62.0, 51.0], vec![third.id]));
}

#[test]
fn t_rebuild_06_a_feature_that_fails_in_the_replay_is_the_one_that_is_flagged() {
    let cases = [
        (KernelError::Crash, FailureCode::KernelCrash),
        (KernelError::ImportFailed { reason: "it is gone".into() }, FailureCode::ImportFailed),
    ];
    for (error, code) in cases {
        let rig = Rig::new();
        let original = part([0.0, 50.0, 100.0].map(|offset| cube(offset, [30.0, 20.0, 10.0])).concat());
        let all = ids(&original);
        let before = rig.build(&original);
        rig.kernel.fail(all[1], error);

        let mut changed = original.clone();
        set_distance(&mut changed.features[5], 12.0);
        rig.kernel.restart();
        let edited = rig.edit(&changed, &before, all[5]).0.unwrap();
        let mut shortened = original.clone();
        shortened.features.pop();
        rig.kernel.restart();
        let deleted = rig.rebuild(&shortened, Some(&before), None).unwrap();
        for (name, built, expected) in [("edit", edited, vec![60.0, 112.0]), ("deletion", deleted, vec![60.0])] {
            assert_eq!(built.failures.keys().collect::<Vec<_>>(), [&all[1]], "{name}, {code:?}");
            assert_eq!(built.failures[&all[1]].code, code, "{name}");
            assert_eq!(heights(&built), expected, "{name}, {code:?}");
        }
    }
}

#[test]
fn t_rebuild_06_a_worker_that_keeps_dying_does_not_loop() {
    let rig = Rig::new();
    let original = part(cube(0.0, [30.0, 20.0, 10.0]));
    let [sketch, solid] = [original.features[0].id, original.features[1].id];
    let before = rig.build(&original);
    rig.kernel.restart();
    rig.kernel.fail(sketch, KernelError::Crash);
    let mut changed = original.clone();
    set_distance(&mut changed.features[1], 12.0);
    let (result, sent) = rig.edit(&changed, &before, solid);
    let failure = result.unwrap_err();
    assert_eq!((failure.feature, failure.details), (solid, json!({ "blocked_by": sketch })));
    assert!(failure.message.contains("the geometry worker crashed"), "{}", failure.message);
    assert_eq!(sent, [solid, sketch]);
}
