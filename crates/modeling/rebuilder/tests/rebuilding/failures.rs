//! Which failures refuse an edit, and which are flagged.

use allsmith_doc_model::{
    AxisRef, BodyId, BodyOperation, BooleanOperation, Feature, FeatureKind, PlaneRef, SketchGeometry,
};
use allsmith_kernel_proto::KernelError;
use allsmith_rebuilder::{BuiltPart, FailureCode, FeatureStatus};
use serde_json::json;

use crate::common::{Rig, cube, extrude, feature, fillet, heights, ids, is_ok, part, set_distance, sketch, top};

#[test]
fn t_rebuild_02_an_edit_that_cannot_be_built_is_refused_with_the_reason() {
    let solid = cube(0.0, [30.0, 20.0, 10.0]);
    let id = solid[1].id;
    let shell = feature(FeatureKind::Shell { openings: vec![top(id)], thickness: 5.0, outward: false });
    let mut open = sketch(PlaneRef::Xy { offset: 0.0 }, 5.0, 5.0);
    if let FeatureKind::Sketch { sketch } = &mut open.kind {
        let is_line = |geometry: &SketchGeometry| matches!(geometry, SketchGeometry::Line { .. });
        let first_line = sketch.entities.iter().position(|entity| is_line(&entity.geometry)).unwrap();
        sketch.entities.truncate(first_line + 1);
    }
    let crossed = sketch(PlaneRef::Xy { offset: 0.0 }, 5.0, 5.0);
    let use_of = |sketch: &Feature| extrude(sketch.id, 5.0, Default::default());
    let (from_open, from_crossed) = (use_of(&open), use_of(&crossed));
    let cases = [
        (None, fillet(id, 6.0), "the fillet is too large for the body"),
        (None, shell, "the walls are thicker than the body"),
        (Some(open), from_open, "the sketch has no closed profile"),
        (Some(crossed), from_crossed, "the profile crosses itself"),
    ];
    for (extra, added, reason) in cases {
        let rig = Rig::new();
        let mut part = part(solid.iter().cloned().chain(extra));
        let before = rig.build(&part);
        // The fake cannot see that lines cross, so it has to be told.
        if reason.contains("crosses") {
            rig.kernel.fail(added.id, KernelError::Rejected { reason: reason.into() });
        }
        let id = added.id;
        part.features.push(added);
        let failure = rig.edit(&part, &before, id).0.unwrap_err();
        assert_eq!((failure.feature, failure.code), (id, FailureCode::BuildFailed), "{reason}");
        assert_eq!(failure.message, reason);
    }
}

#[test]
fn t_rebuild_03_a_later_failure_blocks_only_what_depends_on_it() {
    let rig = Rig::new();
    let [base, solid] = cube(0.0, [30.0, 20.0, 10.0]);
    let round = fillet(solid.id, 2.0);
    let on_top = sketch(PlaneRef::on(top(solid.id)), 5.0, 5.0);
    let tower = extrude(on_top.id, 5.0, Default::default());
    let [far, block] = cube(100.0, [4.0, 4.0, 4.0]);
    let [solid_id, round_id, on_top_id, tower_id, block_id] =
        [&solid, &round, &on_top, &tower, &block].map(|feature| feature.id);
    let original = part([base, solid, round, on_top, tower, far, block]);
    let before = rig.build(&original);
    assert!(before.failures.is_empty());

    rig.kernel.fail(on_top_id, KernelError::RefAmbiguous { reference: top(solid_id) });
    let mut changed = original.clone();
    set_distance(&mut changed.features[1], 3.0);
    let built = rig.edit(&changed, &before, solid_id).0.unwrap();
    assert_eq!(built.failures.len(), 2);
    assert_eq!(built.failures[&round_id].code, FailureCode::BuildFailed);
    assert_eq!(built.failures[&on_top_id].code, FailureCode::RefAmbiguous);
    assert_eq!(built.failures[&on_top_id].details, json!({ "reference": top(solid_id) }));
    assert_eq!(built.statuses[&tower_id], FeatureStatus::Skipped { blocked_by: on_top_id });
    assert!(is_ok(&built, block_id));
    assert_eq!(heights(&built), [3.0, 104.0], "the unrelated block builds on the last good state");
    assert!(!built.states.contains_key(&tower_id) && !built.states.contains_key(&round_id));
}

/// Without a named body the worker takes the latest one that is left.
#[test]
fn t_rebuild_03_a_feature_without_a_named_body_never_changes_another_one() {
    let body = |feature: &Feature| BodyId { feature: feature.id, index: 0 };
    let subtract = |from: &Feature, tool: &Feature| {
        let (target, tools) = (body(from), vec![body(tool)]);
        feature(FeatureKind::Boolean { target, tools, operation: BooleanOperation::Cut })
    };
    let [[base_a, a], [base_b, b], [base_c, c]] = [0.0, 5.0, 8.0].map(|offset| cube(offset, [30.0, 20.0, 10.0]));
    let a_without_b = subtract(&a, &b);
    let profile = sketch(PlaneRef::Xy { offset: 0.0 }, 4.0, 4.0);
    let cut = extrude(profile.id, 50.0, BodyOperation::Cut { target: None });
    let [a_id, b_id, c_id, boolean_id, cut_id] = [&a, &b, &c, &a_without_b, &cut].map(|feature| feature.id);
    let uses_up_the_latest = part([base_a, a, base_b, b, a_without_b, profile, cut]);
    let mut leaves_the_latest = uses_up_the_latest.clone();
    leaves_the_latest.features.splice(4..4, [base_c, c]);

    let skipped = |blocked_by| FeatureStatus::Skipped { blocked_by };
    let fine = FeatureStatus::Ok { under_constrained: vec![], remark: None };
    let cases = [
        ("the first body is cut", &uses_up_the_latest, None, fine.clone()),
        ("the second body was to be used up", &uses_up_the_latest, Some(boolean_id), skipped(boolean_id)),
        ("the first body is missing", &uses_up_the_latest, Some(a_id), skipped(a_id)),
        ("the second body is missing", &uses_up_the_latest, Some(b_id), skipped(b_id)),
        ("the third body is there either way", &leaves_the_latest, Some(boolean_id), fine),
        ("the third body is missing", &leaves_the_latest, Some(c_id), skipped(c_id)),
    ];
    for (name, part, broken, expected) in cases {
        let rig = Rig::new();
        if let Some(broken) = broken {
            rig.kernel.fail(broken, KernelError::Rejected { reason: "too thin".into() });
        }
        assert_eq!(rig.build(part).statuses[&cut_id], expected, "{name}");
    }
}

#[test]
fn t_rebuild_03_a_pattern_depends_on_its_source_and_not_on_newer_bodies() {
    let rig = Rig::new();
    let [base, solid] = cube(0.0, [30.0, 20.0, 10.0]);
    let profile = sketch(PlaneRef::Xy { offset: 0.0 }, 2.0, 2.0);
    let cut = extrude(profile.id, 5.0, BodyOperation::Cut { target: None });
    let [far, block] = cube(100.0, [4.0, 4.0, 4.0]);
    let pattern =
        FeatureKind::LinearPattern { source: vec![cut.id], axis: AxisRef::X, spacing: 5.0, count: 3, second: None };
    let pattern = feature(pattern);
    let (block_id, pattern_id) = (block.id, pattern.id);
    rig.kernel.fail(block_id, KernelError::Rejected { reason: "too thin".into() });
    let built = rig.build(&part([base, solid, profile, cut, far, block, pattern]));
    assert_eq!(built.failures.keys().collect::<Vec<_>>(), [&block_id]);
    assert!(is_ok(&built, pattern_id), "{:?}", built.statuses[&pattern_id]);
}

#[test]
fn t_rebuild_04_flagged_features_recover_when_the_cause_is_fixed() {
    let rig = Rig::new();
    let [base, solid] = cube(0.0, [30.0, 20.0, 10.0]);
    let round = fillet(solid.id, 4.0);
    let (solid_id, round_id) = (solid.id, round.id);
    let original = part([base, solid, round]);
    let before = rig.build(&original);
    let mut thin = original.clone();
    set_distance(&mut thin.features[1], 6.0);
    let broken = rig.edit(&thin, &before, solid_id).0.unwrap();
    assert_eq!(broken.failures[&round_id].code, FailureCode::BuildFailed);
    let fixed = rig.edit(&original, &broken, solid_id).0.unwrap();
    assert!(fixed.failures.is_empty() && is_ok(&fixed, round_id));
    assert_eq!(fixed.states, before.states);
    assert_eq!(fixed.topology, before.topology);
}

#[test]
fn t_rebuild_05_a_worker_death_flags_only_the_step_that_caused_it() {
    let cases = [
        ("crash", KernelError::Crash, FailureCode::KernelCrash),
        ("timeout", KernelError::Timeout, FailureCode::KernelTimeout),
    ];
    for (name, error, code) in cases {
        let rig = Rig::new();
        let original = part([0.0, 50.0, 100.0].map(|offset| cube(offset, [30.0, 20.0, 10.0])).concat());
        let all = ids(&original);
        let before = rig.build(&original);
        rig.kernel.fail(all[3], error);
        let mut changed = original.clone();
        set_distance(&mut changed.features[1], 11.0);
        let built = rig.edit(&changed, &before, all[1]).0.unwrap();
        assert_eq!(built.failures.len(), 1, "{name}");
        assert_eq!(built.failures[&all[3]].code, code, "{name}");
        assert_eq!(heights(&built), [11.0, 110.0], "{name}: earlier and independent later steps are kept");

        set_distance(&mut changed.features[5], 12.0);
        let (later, sent) = rig.edit(&changed, &built, all[5]);
        let later = later.unwrap();
        assert_eq!(later.failures.len(), 1, "{name}");
        assert_eq!(sent, [all[5]], "{name}: a step that killed the worker is not tried after every edit");
        rig.kernel.repair(all[3]);
        set_distance(&mut changed.features[3], 13.0);
        let retried = rig.edit(&changed, &later, all[3]).0.unwrap();
        assert_eq!(heights(&retried), [11.0, 63.0, 112.0], "{name}: editing the step itself tries again");
    }
}

/// Each try to start the worker can take as long as the first.
#[test]
fn t_rebuild_05_without_a_worker_nothing_is_tried_twice() {
    let rig = Rig::new();
    let mut part = part([0.0, 50.0, 100.0].map(|offset| cube(offset, [30.0, 20.0, 10.0])).concat());
    let unavailable = KernelError::Unavailable { reason: "it is missing".into() };
    let before = rig.build(&part);
    part.features.pop();
    let cases = [("while building", None), ("while looking at what was built before", Some(&before))];
    for (name, before) in cases {
        rig.kernel.restart();
        rig.kernel.reset_counts();
        rig.kernel.fail_next(unavailable.clone());
        let built = rig.rebuild(&part, before, None).unwrap();
        assert_eq!(rig.kernel.calls(), 1, "{name}");
        for id in ids(&part) {
            assert!(!is_ok(&built, id), "{name}");
        }
        for failure in built.failures.values() {
            assert_eq!(failure.code, FailureCode::KernelUnavailable, "{name}");
            assert_eq!(failure.message, unavailable.to_string(), "{name}");
        }
        rig.kernel.fail_next(unavailable.clone());
        let refused = rig.rebuild(&part, Some(&built), Some(part.features[1].id)).unwrap_err();
        assert_eq!(
            (refused.code, refused.message),
            (FailureCode::KernelUnavailable, unavailable.to_string()),
            "{name}"
        );
        let healed = rig.rebuild(&part, Some(&built), None).unwrap();
        assert!(healed.failures.is_empty(), "{name}: the next rebuild tries again");
    }

    let other = crate::common::part(cube(0.0, [5.0, 5.0, 5.0]));
    rig.kernel.reset_counts();
    rig.kernel.fail_next(unavailable);
    let built = rig.rebuilder.rebuild_all([(&part, None), (&other, None)]).unwrap();
    assert_eq!(rig.kernel.calls(), 1, "the second part is not worth another try");
    assert!(built.iter().all(|built| !built.failures.is_empty()));
}

#[test]
fn t_rebuild_07_an_imported_base_is_loaded_from_the_stored_file() {
    let rig = Rig::new();
    let import =
        |file: &str| feature(FeatureKind::Imported { file: file.to_owned(), source_name: "Gear.step".to_owned() });
    let base = import("base.step");
    let on_top = sketch(PlaneRef::on(top(base.id)), 5.0, 5.0);
    let tower = extrude(on_top.id, 5.0, Default::default());
    let built = rig.build(&part([base, on_top, tower]));
    assert!(built.failures.is_empty());
    assert_eq!(heights(&built), [10.0, 15.0]);

    let lost = import("gone.step");
    let id = lost.id;
    let part = part([lost]);
    let flagged = rig.build(&part);
    assert_eq!(flagged.failures[&id].code, FailureCode::ImportFailed);
    assert_eq!(flagged.failures[&id].message, "gone.step is missing");
    assert_eq!(rig.rebuild(&part, None, Some(id)).unwrap_err().code, FailureCode::ImportFailed);
}

#[test]
fn a_step_on_top_of_a_broken_one_is_refused_and_names_the_cause() {
    let rig = Rig::new();
    let [base, solid] = cube(0.0, [30.0, 20.0, 10.0]);
    let solid_id = solid.id;
    rig.kernel.fail(solid_id, KernelError::Rejected { reason: "too thin".into() });
    let mut part = part([base, solid]);
    let before = rig.build(&part);
    let round = fillet(solid_id, 1.0);
    let id = round.id;
    part.features.push(round);
    let (result, sent) = rig.edit(&part, &before, id);
    let failure = result.unwrap_err();
    assert_eq!((failure.feature, failure.code), (id, FailureCode::BuildFailed));
    assert_eq!(failure.details, json!({ "blocked_by": solid_id }));
    assert_eq!(failure.message, "it depends on a feature that is broken (too thin); repair that one first");
    assert_eq!(sent, []);
}

#[test]
fn t_rebuild_21_steps_that_change_together_are_built_once() {
    let rig = Rig::new();
    let rounded = |at: u32| {
        let [sketch, solid] = cube(f64::from(at) * 20.0, [30.0, 20.0, 10.0]);
        let round = fillet(solid.id, 4.0);
        [sketch, solid, round]
    };
    let original = part((0..4).flat_map(rounded));
    let all = ids(&original);
    let before = rig.build(&original);
    let with = |[second, third]: [f64; 2], radius: f64| {
        let mut changed = original.clone();
        set_distance(&mut changed.features[4], second);
        set_distance(&mut changed.features[7], third);
        changed.features[11] = Feature { id: all[11], ..fillet(all[10], radius) };
        changed
    };
    let edits = [(all[4], true), (all[7], true), (all[11], true)];
    let failed = |built: &BuiltPart| built.failures.keys().copied().collect::<Vec<_>>();

    let (built, sent) = rig.edit_all(&with([15.0, 16.0], 3.0), &before, &edits);
    assert_eq!((sent, heights(&built.unwrap())), (all[4..].to_vec(), vec![10.0, 35.0, 56.0, 70.0]));
    let refused = rig.edit_all(&with([15.0, 16.0], 6.0), &before, &edits).0.unwrap_err();
    assert_eq!((refused.feature, refused.code), (all[11], FailureCode::BuildFailed));
    let flagged = rig.edit_all(&with([15.0, 6.0], 3.0), &before, &edits).0.unwrap();
    assert_eq!(failed(&flagged), [all[8]], "the rounding of the third box did not change itself");

    let broken = rig.build(&with([10.0, 10.0], 6.0));
    assert_eq!(failed(&broken), [all[11]]);
    let edits = [(all[4], true), (all[7], true), (all[11], false)];
    let still_broken = rig.edit_all(&with([15.0, 16.0], 7.0), &broken, &edits).0.unwrap();
    assert_eq!((failed(&still_broken), heights(&still_broken)), (vec![all[11]], vec![10.0, 35.0, 56.0, 70.0]));
}
