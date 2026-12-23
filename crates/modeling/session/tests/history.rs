mod common;

use allsmith_doc_model::Command;
use allsmith_session::{Actor, ErrorCode, SessionEvent};
use common::{Rig, add_part, code, height, resize};

#[test]
fn t_session_05_an_agent_undoes_the_users_step() {
    let rig = Rig::app();
    let part = rig.add_box("Base", [30.0, 20.0, 10.0]);
    rig.user(vec![resize(&part, 25.0)]).unwrap();
    let events = rig.events();
    let undone = rig.session.undo(Actor::Agent, Some(rig.revision())).unwrap();
    assert_eq!(height(&rig.session, part.part), 10.0);
    let redo = rig.session.snapshot().redo.clone().unwrap();
    assert_eq!((redo.label.as_str(), redo.actor), ("Edit extrude", Actor::User), "the step stays the user's");
    let redone = rig.session.redo(Actor::Agent, Some(undone.revision)).unwrap();
    assert_eq!(height(&rig.session, part.part), 25.0);
    assert_eq!(redone.revision, undone.revision + 1);
    let events = events.lock().unwrap();
    let labels = events.iter().map(|event| match event {
        SessionEvent::Changed { actor, label, .. } => (*actor, label.as_str()),
        other => panic!("{other:?}"),
    });
    assert_eq!(
        labels.collect::<Vec<_>>(),
        [(Actor::Agent, "Undo: Edit extrude"), (Actor::Agent, "Redo: Edit extrude")]
    );
}

#[test]
fn t_session_06_an_empty_history_has_nothing_to_undo_or_redo() {
    let rig = Rig::app();
    let before = rig.fingerprint();
    assert_eq!(code(rig.session.undo(Actor::User, None)), ErrorCode::NothingToUndo);
    assert_eq!(code(rig.session.redo(Actor::User, None)), ErrorCode::NothingToRedo);
    assert_eq!(rig.fingerprint(), before);
}

#[test]
fn t_session_07_a_new_command_clears_what_could_be_redone() {
    let rig = Rig::app();
    rig.user(vec![add_part("A")]).unwrap();
    rig.user(vec![add_part("B")]).unwrap();
    rig.session.undo(Actor::User, None).unwrap();
    assert!(rig.session.snapshot().redo.is_some());
    assert_eq!(code(rig.user(vec![add_part(" ")])), ErrorCode::InvalidArgs);
    assert!(rig.session.snapshot().redo.is_some(), "a refused command clears nothing");
    rig.user(vec![add_part("C")]).unwrap();
    assert!(rig.session.snapshot().redo.is_none());
    assert_eq!(code(rig.session.redo(Actor::User, None)), ErrorCode::NothingToRedo);
}

#[test]
fn t_session_08_undoing_and_redoing_everything_restores_each_state() {
    let rig = Rig::app();
    let mut states = vec![rig.session.snapshot()];
    let part = rig.add_box("Base", [30.0, 20.0, 10.0]);
    states.push(rig.session.snapshot());
    for height in [11.0, 12.0, 13.0] {
        rig.user(vec![resize(&part, height)]).unwrap();
        states.push(rig.session.snapshot());
    }
    rig.user(vec![Command::DeletePart { part: part.part }]).unwrap();
    states.push(rig.session.snapshot());

    rig.kernel.reset_counts();
    let mut revision = rig.revision();
    let mut check = |expected: usize| {
        let now = rig.session.snapshot();
        assert_eq!(now.project, states[expected].project, "state {expected}");
        assert_eq!(now.parts, states[expected].parts, "state {expected}");
        assert_eq!(now.revision, revision + 1);
        revision = now.revision;
    };
    for expected in (0..5).rev() {
        rig.session.undo(Actor::User, None).unwrap();
        check(expected);
    }
    for expected in 1..6 {
        rig.session.redo(Actor::User, None).unwrap();
        check(expected);
    }
    assert_eq!(rig.kernel.calls(), 0, "the geometry of recent steps is still there");
}

#[test]
fn undoing_past_the_kept_geometry_builds_it_again() {
    let rig = Rig::app();
    let part = rig.add_box("Base", [30.0, 20.0, 1.0]);
    for step in 2..=60 {
        rig.user(vec![resize(&part, f64::from(step))]).unwrap();
    }
    for step in (1..60).rev() {
        rig.session.undo(Actor::User, None).unwrap();
        assert_eq!(height(&rig.session, part.part), f64::from(step));
    }
    for step in 2..=60 {
        rig.session.redo(Actor::User, None).unwrap();
        assert_eq!(height(&rig.session, part.part), f64::from(step));
    }
}

#[test]
fn restored_geometry_still_builds_after_the_worker_restarted() {
    let rig = Rig::app();
    let part = rig.add_box("Base", [30.0, 20.0, 10.0]);
    rig.user(vec![resize(&part, 20.0)]).unwrap();
    rig.kernel.restart();
    rig.session.undo(Actor::User, None).unwrap();
    rig.stack(&part);
    assert_eq!(height(&rig.session, part.part), 15.0);
}
