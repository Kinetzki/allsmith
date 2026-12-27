//! What agents may do with the project's files: save them, and bring back what a crash has left.

use std::sync::Arc;

use allsmith_doc_model::files::to_files;
use allsmith_session::{Actor, ErrorCode, HostMode, Recovery, SessionEvent};

use crate::common::{Rig, add_part, code, resize};

/// Saved with one part, which was made higher before the crash.
fn crashed() -> Rig {
    let rig = Rig::app();
    let part = rig.add_box("Base", [30.0, 20.0, 10.0]);
    rig.session.save().unwrap();
    rig.user(vec![resize(&part, 25.0)]).unwrap();
    rig
}

fn started_again(before: &Rig) -> Rig {
    Rig::reopen(HostMode::App, before.repository.clone()).unwrap()
}

#[test]
fn t_session_46_an_agent_saves_only_what_it_has_read() {
    let rig = Rig::app();
    rig.agent(rig.base(), vec![add_part("Theirs")]).unwrap();
    let read = rig.base();
    rig.user(vec![add_part("Mine")]).unwrap();
    let before = rig.fingerprint();
    assert_eq!(code(rig.session.save_for_agent(read)), ErrorCode::StaleRevision);
    assert_eq!(code(rig.session.save_for_agent(None)), ErrorCode::InvalidArgs);
    assert_eq!((rig.fingerprint(), rig.repository.files()), (before, None));

    let events = rig.events();
    rig.session.save_for_agent(rig.base()).unwrap();
    let saved = rig.session.snapshot();
    assert!(!saved.dirty);
    assert_eq!(rig.repository.files(), Some(to_files(&saved.project)), "with the change of the user");
    assert_eq!(*events.lock().unwrap(), [SessionEvent::Saved { revision: saved.revision }]);
    rig.session.undo(Actor::Agent, rig.base()).unwrap();
    assert_eq!(rig.session.snapshot().project.parts.len(), 1);
}

#[test]
fn t_session_46_a_save_that_fails_or_comes_from_outside_leaves_the_work_unsaved() {
    let rig = Rig::app();
    rig.agent(rig.base(), vec![add_part("A")]).unwrap();
    let before = rig.fingerprint();
    rig.repository.fail_saves(true);
    assert_eq!(code(rig.session.save_for_agent(rig.base())), ErrorCode::SaveFailed);
    rig.repository.fail_saves(false);
    rig.session.admit_agents(false);
    assert_eq!(code(rig.session.save_for_agent(rig.base())), ErrorCode::Cancelled);
    assert_eq!(rig.fingerprint(), before);
    assert!(rig.session.snapshot().dirty);
}

#[test]
fn t_session_46_without_a_window_there_is_nothing_left_to_save() {
    let rig = Rig::new(HostMode::Headless);
    rig.agent(rig.base(), vec![add_part("A")]).unwrap();
    let files = rig.repository.files();
    rig.session.save_for_agent(rig.base()).unwrap();
    assert!(files.is_some() && rig.repository.files() == files);
}

#[test]
fn t_session_47_an_agent_restores_what_a_crash_has_left_as_one_step() {
    let first = crashed();
    let rig = started_again(&first);
    let on_disk = Arc::clone(&rig.session.snapshot().project);
    assert_eq!(code(rig.agent(rig.base(), vec![add_part("Too early")])), ErrorCode::RecoveryPending);
    assert_eq!(code(rig.session.save_for_agent(rig.base())), ErrorCode::RecoveryPending);
    assert_eq!(code(rig.session.restore_for_agent(Some(1))), ErrorCode::StaleRevision);
    assert_eq!(rig.session.recovery(), Recovery::Available);

    let restored = rig.session.restore_for_agent(rig.base()).unwrap();
    let now = rig.session.snapshot();
    assert_eq!((restored.revision, &now.project), (now.revision, &first.session.snapshot().project));
    assert_eq!(rig.session.recovery(), Recovery::None);
    assert!(now.dirty, "it is not saved by that");
    assert_eq!(now.undo.as_ref().unwrap().actor, Actor::Agent);
    rig.session.undo(Actor::User, None).unwrap();
    assert_eq!(rig.session.snapshot().project, on_disk);
    assert_eq!(code(rig.session.restore_for_agent(rig.base())), ErrorCode::NotFound, "there is nothing left");
}

type Spoils = fn(&Rig);

#[test]
fn t_session_47_what_cannot_be_restored_stays_for_the_user_to_decide() {
    let spoiled: [(Spoils, ErrorCode, Recovery); 2] = [
        (|rig| rig.repository.change_outside("project.json"), ErrorCode::ExternalChangeConflict, Recovery::Available),
        (|rig| rig.repository.damage_journal(), ErrorCode::CorruptFile, Recovery::Damaged),
    ];
    for (spoil, expected, recovery) in spoiled {
        let first = crashed();
        spoil(&first);
        let rig = started_again(&first);
        let before = rig.fingerprint();
        assert_eq!(code(rig.session.restore_for_agent(rig.base())), expected);
        assert_eq!((rig.fingerprint(), rig.session.recovery()), (before, recovery));
    }
}
