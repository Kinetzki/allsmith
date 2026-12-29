use std::sync::Arc;

use allsmith_doc_model::{
    Command, ConstraintId, ConstraintRule, ExportItem, Feature, FeatureId, FeatureKind, PartId, PlaneRef, ShapeKind,
    ShapeRef, SketchConstraint, SketchEdit,
};
use allsmith_kernel_proto::KernelError;
use allsmith_rebuilder::{FailureCode, FeatureStatus};
use allsmith_session::{
    Actor, ChangedItem, ErrorCode, SessionEvent,
    testing::samples::{box_part, rectangle, sketch},
};
use serde_json::json;

use crate::common::{Rig, add, add_part, cap, code, height, resize};

#[test]
fn t_session_01_a_valid_command_makes_one_revision_and_one_undo_step() {
    let rig = Rig::app();
    let events = rig.events();
    let before = rig.session.snapshot();
    assert!(!before.dirty);
    let part = box_part("Base", [30.0, 20.0, 10.0]);
    let outcome = rig.user(part.commands.clone()).unwrap();
    let after = rig.session.snapshot();
    assert_eq!((outcome.revision, after.revision), (before.revision + 1, before.revision + 1));
    assert_eq!(outcome.changed, [ChangedItem::Part(part.part)]);
    assert!(outcome.failures.is_empty() && outcome.skipped.is_empty() && outcome.warnings.is_empty());
    assert!(after.dirty);
    let step = after.undo.as_ref().unwrap();
    assert_eq!((step.label.as_str(), step.actor), ("Add part and 2 more", Actor::User));
    assert_eq!(height(&rig.session, part.part), 10.0);
    let changed = SessionEvent::Changed {
        revision: outcome.revision,
        actor: Actor::User,
        label: "Add part and 2 more".into(),
        changed: outcome.changed,
    };
    assert_eq!(*events.lock().unwrap(), [changed]);

    assert_eq!(before.project.parts.len(), 0, "an older snapshot never changes");
    rig.session.undo(Actor::User, None).unwrap();
    assert_eq!(rig.session.snapshot().project, before.project, "one undo takes it all back");
}

#[test]
fn t_session_02_a_refused_change_leaves_no_trace() {
    let rig = Rig::app();
    let part = rig.add_box("Base", [30.0, 20.0, 10.0]);
    let mut crossed = rectangle(PlaneRef::Xy { offset: 0.0 }, 5.0, 5.0);
    let line = crossed.entities[4].id;
    let (start, end) = (crossed.entities[0].id, crossed.entities[1].id);
    let distance = |value| ConstraintRule::Distance { a: start, b: end, value };
    let rules = [distance(5.0), distance(9.0), ConstraintRule::Horizontal { line }];
    crossed.constraints = rules.map(|rule| SketchConstraint { id: ConstraintId::new(), rule }).into();
    let mut conflicting = sketch(PlaneRef::Xy { offset: 0.0 }, 1.0, 1.0);
    conflicting.kind = FeatureKind::Sketch { sketch: crossed };
    let edge = |name: String| ShapeRef { kind: ShapeKind::Edge, name, neighbors: vec![] };
    let fillet = |radius, edge| {
        let kind = FeatureKind::Fillet { edges: vec![edge], radius };
        add(part.part, Feature { id: FeatureId::new(), name: String::new(), kind })
    };
    let real_edge = edge(format!("{0}/cap/end|{0}/side/1", part.extrude));
    let lost_edge = edge(format!("{0}/cap/end|{0}/side/9", part.extrude));
    let cases = [
        ("no commands", vec![], ErrorCode::InvalidArgs),
        ("negative length", vec![resize(&part, -1.0)], ErrorCode::InvalidArgs),
        ("unknown part", vec![Command::DeletePart { part: PartId::new() }], ErrorCode::NotFound),
        ("oversize fillet", vec![fillet(500.0, real_edge)], ErrorCode::BuildFailed),
        ("lost edge", vec![fillet(1.0, lost_edge)], ErrorCode::RefLost),
        ("conflicting sketch", vec![add(part.part, conflicting)], ErrorCode::SketchConflict),
        ("second of two fails", vec![add_part("Fine"), resize(&part, f64::NAN)], ErrorCode::InvalidArgs),
    ];
    let before = rig.fingerprint();
    let topology = rig.session.view().topology(part.part).unwrap();
    for (name, commands, expected) in cases {
        assert_eq!(code(rig.user(commands)), expected, "{name}");
        assert_eq!(rig.fingerprint(), before, "{name}");
        assert!(Arc::ptr_eq(&rig.session.view().topology(part.part).unwrap(), &topology), "{name}");
    }
}

#[test]
fn t_session_19_a_change_that_changes_nothing_leaves_no_trace() {
    let rig = Rig::app();
    let part = rig.add_box("Base", [30.0, 20.0, 10.0]);
    let snapshot = rig.session.snapshot();
    let FeatureKind::Sketch { sketch } = &snapshot.project.parts[0].features[0].kind else { panic!("not a sketch") };
    let corner = sketch.entities[0].id;
    let edit = |edit| Command::EditSketch { part: part.part, sketch: part.sketch, edits: vec![edit] };
    let fixed =
        SketchConstraint { id: ConstraintId::new(), rule: ConstraintRule::Fixed { point: corner, at: [0.0, 0.0] } };
    rig.user(vec![edit(SketchEdit::AddConstraint { constraint: fixed })]).unwrap();
    rig.user(vec![resize(&part, 12.0)]).unwrap();
    rig.session.undo(Actor::User, None).unwrap();
    let (before, events) = (rig.fingerprint(), rig.events());
    let cases = [
        ("the same number", vec![resize(&part, 10.0)]),
        ("the same name", vec![Command::RenamePart { part: part.part, name: "Base".into() }]),
        ("there and back", vec![resize(&part, 12.0), resize(&part, 10.0)]),
        ("a drag of a fixed point", vec![edit(SketchEdit::MovePoint { point: corner, to: [-4.0, 3.0] })]),
    ];
    for (name, commands) in cases {
        let alone = rig.user(commands.clone()).unwrap();
        let (_, together) = rig.session.transaction(Actor::User, None, "Script", |all| all.apply(commands)).unwrap();
        for outcome in [alone, together] {
            assert_eq!((outcome.revision, outcome.changed), (rig.revision(), vec![]), "{name}");
        }
        assert_eq!(rig.fingerprint(), before, "{name}: what was undone can still be redone");
    }
    assert!(!events.lock().unwrap().iter().any(|event| matches!(event, SessionEvent::Changed { .. })));
}

#[test]
fn t_session_03_stale_agent_change_is_rejected() {
    let rig = Rig::app();
    let stale = rig.revision();
    let part = rig.add_box("Base", [30.0, 20.0, 10.0]);
    let now = rig.revision();
    let before = rig.fingerprint();
    let attempts = |base| {
        [
            ("apply", rig.agent(base, vec![resize(&part, 5.0)])),
            ("undo", rig.session.undo(Actor::Agent, base)),
            ("redo", rig.session.redo(Actor::Agent, base)),
            ("transaction", rig.session.transaction(Actor::Agent, base, "t", |_| Ok(())).map(|(_, outcome)| outcome)),
        ]
    };
    for (name, result) in attempts(Some(stale)).into_iter().chain(attempts(Some(now + 1))) {
        let error = result.unwrap_err();
        assert_eq!(
            (error.code, error.details),
            (ErrorCode::StaleRevision, json!({ "current_revision": now })),
            "{name}"
        );
    }
    for (name, result) in attempts(None) {
        assert_eq!(code(result), ErrorCode::InvalidArgs, "{name} without a base");
    }
    assert_eq!(rig.fingerprint(), before);
    assert_eq!(rig.agent(Some(now), vec![resize(&part, 5.0)]).unwrap().revision, now + 1);
}

#[test]
fn t_session_04_breaking_a_later_step_succeeds_and_lists_the_damage() {
    let rig = Rig::app();
    let part = rig.add_box("Base", [30.0, 20.0, 10.0]);
    let (on_top, tower) = rig.stack(&part);
    let lost = KernelError::RefLost { reference: cap(part.extrude, "end") };
    rig.kernel.fail(on_top, lost);
    let outcome = rig.user(vec![resize(&part, 12.0)]).unwrap();
    let failure = &outcome.failures[0];
    assert_eq!((outcome.failures.len(), failure.feature, failure.code), (1, on_top, FailureCode::RefLost));
    assert_eq!(outcome.skipped, [tower]);
    let snapshot = rig.session.snapshot();
    let statuses = &snapshot.parts[&part.part].features;
    assert_eq!(statuses[&tower], FeatureStatus::Skipped { blocked_by: on_top });
    assert_eq!(height(&rig.session, part.part), 12.0);

    let unrelated = rig.user(vec![add_part("Other")]).unwrap();
    assert_eq!(unrelated.failures, outcome.failures, "earlier breakage stays listed");

    rig.kernel.repair(on_top);
    let repaired = rig.user(vec![resize(&part, 13.0)]).unwrap();
    assert!(repaired.failures.is_empty() && repaired.skipped.is_empty());
    assert_eq!(height(&rig.session, part.part), 18.0);
}

#[test]
fn t_session_14_of_two_changes_on_one_base_only_one_applies() {
    let rig = Rig::app();
    let base = rig.revision();
    let results: Vec<_> = std::thread::scope(|scope| {
        let threads = ["A", "B"].map(|name| scope.spawn(|| rig.agent(Some(base), vec![add_part(name)])));
        threads.into_iter().map(|thread| thread.join().unwrap()).collect()
    });
    let refused: Vec<_> = results.iter().filter_map(|result| result.as_ref().err()).collect();
    assert_eq!(refused.len(), 1);
    assert_eq!(refused[0].code, ErrorCode::StaleRevision);
    assert_eq!(refused[0].details, json!({ "current_revision": base + 1 }));
    assert_eq!(rig.session.snapshot().project.parts.len(), 1);
}

#[test]
fn t_session_16_deleting_a_used_feature_flags_its_users() {
    for (name, face_user) in [("sketch", false), ("face reference", true)] {
        let rig = Rig::app();
        let part = rig.add_box("Base", [30.0, 20.0, 10.0]);
        let (on_top, tower) = rig.stack(&part);
        let deleted = if face_user { part.extrude } else { on_top };
        let outcome = rig.user(vec![Command::DeleteFeature { part: part.part, feature: deleted }]).unwrap();
        let flagged = if face_user { on_top } else { tower };
        let failure = &outcome.failures[0];
        assert_eq!((failure.feature, failure.code), (flagged, FailureCode::RefLost), "{name}");
        assert_eq!(failure.details, json!({ "missing_feature": deleted }), "{name}");
        assert_eq!(outcome.skipped, if face_user { vec![tower] } else { vec![] }, "{name}");

        rig.session.undo(Actor::User, None).unwrap();
        assert_eq!(height(&rig.session, part.part), 15.0, "{name}");
    }
}

#[test]
fn t_seam_01_the_real_document_model_decides_what_applies() {
    let rig = Rig::app();
    let part = rig.add_box("Base", [30.0, 20.0, 10.0]);
    let project = Arc::clone(&rig.session.snapshot().project);
    let renamed = Command::RenamePart { part: part.part, name: "  Bracket ".into() };
    let expected = allsmith_doc_model::apply(&project, &renamed).unwrap();
    rig.user(vec![renamed]).unwrap();
    assert_eq!(*rig.session.snapshot().project, expected);
    let error = rig.user(vec![Command::RenamePart { part: part.part, name: " ".into() }]).unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidArgs);
    assert!(error.details["field"].is_string(), "{error:?}");
    assert_eq!(*rig.session.snapshot().project, expected);
}

#[test]
fn t_seam_02_a_failing_edit_is_refused_and_a_failing_dependent_is_flagged() {
    let rig = Rig::app();
    let part = rig.add_box("Base", [30.0, 20.0, 10.0]);
    let (on_top, _) = rig.stack(&part);
    let impossible = KernelError::Rejected { reason: "too thin".into() };
    rig.kernel.fail(part.extrude, impossible.clone());
    let error = rig.user(vec![resize(&part, 1.0)]).unwrap_err();
    assert_eq!((error.code, error.message.as_str()), (ErrorCode::BuildFailed, "too thin"));
    assert_eq!(error.details, json!({ "feature": part.extrude }));
    assert_eq!(height(&rig.session, part.part), 15.0);
    rig.kernel.repair(part.extrude);
    rig.kernel.fail(on_top, impossible);
    assert_eq!(rig.user(vec![resize(&part, 1.0)]).unwrap().failures[0].feature, on_top);
}

#[test]
fn t_seam_08_a_conflicting_sketch_names_its_constraints() {
    let rig = Rig::app();
    let part = rig.add_box("Base", [30.0, 20.0, 10.0]);
    let project = Arc::clone(&rig.session.snapshot().project);
    let FeatureKind::Sketch { sketch } = &project.parts[0].features[0].kind else { panic!("the first is a sketch") };
    let (a, b) = (sketch.entities[0].id, sketch.entities[1].id);
    let constrain = |value| {
        let id = ConstraintId::new();
        let rule = ConstraintRule::Distance { a, b, value };
        let constraint = SketchConstraint { id, rule };
        let edits = vec![SketchEdit::AddConstraint { constraint }];
        (id, Command::EditSketch { part: part.part, sketch: part.sketch, edits })
    };
    let (first, command) = constrain(40.0);
    rig.user(vec![command]).unwrap();
    let snapshot = rig.session.snapshot();
    let solved = &snapshot.parts[&part.part].sketch_points[&part.sketch];
    let length = (solved[&b][0] - solved[&a][0]).hypot(solved[&b][1] - solved[&a][1]);
    assert!((length - 40.0).abs() < 1e-6, "{length}");

    let (second, command) = constrain(41.0);
    let error = rig.user(vec![command]).unwrap_err();
    assert_eq!(error.code, ErrorCode::SketchConflict);
    let mut named: Vec<ConstraintId> = serde_json::from_value(error.details["constraints"].clone()).unwrap();
    named.sort();
    let mut expected = vec![first, second];
    expected.sort();
    assert_eq!(named, expected);
}

#[test]
fn t_session_92_choosing_what_to_export_is_one_step_and_builds_nothing() {
    let rig = Rig::app();
    let parts = ["Nose", "Plate"].map(|name| rig.add_box(name, [30.0, 20.0, 10.0]).part);
    let choose = |chosen| {
        rig.user(vec![Command::ChooseForExport { items: parts.map(ExportItem::Part).to_vec(), chosen }]).unwrap()
    };
    let left_out = || parts.map(|part| rig.session.snapshot().project.part(part).unwrap().left_out_of_export);
    rig.kernel.reset_counts();
    let before = rig.revision();

    let outcome = choose(false);
    assert_eq!(outcome.revision, before + 1);
    let mut expected = parts.map(ChangedItem::Part);
    expected.sort();
    assert_eq!(outcome.changed, expected);
    assert_eq!(left_out(), [true; 2]);
    assert_eq!(rig.session.snapshot().undo.as_ref().unwrap().label, "Choose what to export");
    let chosen = rig.fingerprint();
    assert!(choose(false).changed.is_empty());
    assert_eq!(rig.fingerprint(), chosen, "both are left out already");

    rig.session.undo(Actor::User, None).unwrap();
    assert_eq!(left_out(), [false; 2]);
    rig.session.redo(Actor::User, None).unwrap();
    assert_eq!(left_out(), [true; 2]);
    assert_eq!(rig.kernel.calls(), 0);
}
