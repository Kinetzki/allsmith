use std::{fs, sync::Arc};

use allsmith_doc_model::{
    Command, apply,
    files::{from_files, to_files},
};
use allsmith_kernel_proto::KernelError;
use allsmith_project_store::{FolderRepository, ProjectRepository};
use allsmith_rebuilder::{FailureCode, FeatureStatus};
use allsmith_session::{
    Actor, ChangeRequest, ErrorCode, HostMode, Recovery, RecoveryAnswer, Session, SessionDeps, SessionEvent, Warning,
    testing::FakeKernel,
};

use crate::common::{Rig, add_part, code, height, resize};

#[test]
fn t_session_10_in_the_app_only_the_user_writes_the_project() {
    let rig = Rig::app();
    let base = rig.revision();
    let events = rig.events();
    rig.agent(Some(base), vec![add_part("Agent")]).unwrap();
    assert!(rig.session.snapshot().dirty);
    assert_eq!(rig.repository.files(), None);
    assert_eq!(rig.repository.journal().len(), 1);

    rig.session.save().unwrap();
    let saved = rig.session.snapshot();
    assert_eq!((saved.dirty, saved.revision), (false, base + 1), "saving is not a change");
    assert_eq!(rig.repository.files(), Some(to_files(&saved.project)));
    assert!(rig.repository.journal().is_empty());
    assert_eq!(events.lock().unwrap().last(), Some(&SessionEvent::Saved { revision: base + 1 }));
    rig.session.undo(Actor::User, None).unwrap();
    assert!(rig.session.snapshot().dirty, "steps from before the save can still be undone");
}

#[test]
fn t_session_11_headless_changes_are_saved_before_the_reply() {
    let rig = Rig::new(HostMode::Headless);
    let is_on_disk = || rig.repository.files() == Some(to_files(&rig.session.snapshot().project));
    rig.agent(rig.base(), vec![add_part("A")]).unwrap();
    assert!(is_on_disk());
    rig.session.undo(Actor::Agent, rig.base()).unwrap();
    assert!(is_on_disk());
    rig.session.redo(Actor::Agent, rig.base()).unwrap();
    assert!(is_on_disk());
    rig.session.transaction(Actor::Agent, rig.base(), "Script", |t| t.apply(vec![add_part("B")])).unwrap();
    assert!(is_on_disk());
    assert_eq!(rig.repository.saves(), 4);
    assert!(rig.repository.journal().is_empty());
    assert!(!rig.session.snapshot().dirty);
}

#[test]
fn t_session_12_a_headless_change_that_cannot_be_saved_is_rolled_back() {
    let rig = Rig::new(HostMode::Headless);
    rig.agent(rig.base(), vec![add_part("A")]).unwrap();
    rig.agent(rig.base(), vec![add_part("B")]).unwrap();
    rig.session.undo(Actor::Agent, rig.base()).unwrap();
    let base = rig.revision();
    let events = rig.events();
    let before = rig.fingerprint();
    rig.repository.fail_saves(true);
    let script = rig.session.transaction(Actor::Agent, Some(base), "t", |t| t.apply(vec![add_part("C")]));
    let attempts = [
        rig.agent(Some(base), vec![add_part("C")]),
        rig.session.undo(Actor::Agent, Some(base)),
        rig.session.redo(Actor::Agent, Some(base)),
        script.map(|(_, outcome)| outcome),
    ];
    for attempt in attempts {
        let error = attempt.unwrap_err();
        assert_eq!(error.code, ErrorCode::SaveFailed);
        assert!(!error.message.contains("disk is full"), "the technical cause belongs in the log: {}", error.message);
    }
    assert_eq!(rig.fingerprint(), before);
    assert!(!events.lock().unwrap().iter().any(|event| matches!(event, SessionEvent::Changed { .. })));
    rig.repository.fail_saves(false);
    assert_eq!(rig.agent(Some(base), vec![add_part("C")]).unwrap().revision, base + 1);
}

#[test]
fn t_session_13_work_goes_on_without_a_journal() {
    let rig = Rig::app();
    rig.user(vec![add_part("A")]).unwrap();
    rig.repository.fail_journal(true);
    let base = rig.revision();
    let outcome = rig.user(vec![add_part("B")]).unwrap();
    assert_eq!((outcome.revision, outcome.warnings), (base + 1, vec![Warning::RecoveryUnavailable]));
    assert!(rig.session.snapshot().unprotected, "whoever looks later learns about it, too");
    rig.repository.fail_journal(false);
    assert!(rig.user(vec![add_part("C")]).unwrap().warnings.is_empty());
    assert!(!rig.session.snapshot().unprotected);

    let reopened = Rig::reopen(HostMode::App, rig.repository.clone()).unwrap();
    reopened.session.recover(RecoveryAnswer::Restore).unwrap();
    assert_eq!(reopened.session.snapshot().project, rig.session.snapshot().project, "B is made up for with C");
}

#[test]
fn t_session_13_a_lost_journal_is_replaced_by_one_with_all_unsaved_work() {
    let rig = Rig::app();
    rig.user(vec![add_part("Saved")]).unwrap();
    rig.session.save().unwrap();
    rig.user(vec![add_part("A")]).unwrap();
    rig.repository.lose_journal();
    assert_eq!(rig.user(vec![add_part("B")]).unwrap().warnings, []);
    assert_eq!(rig.repository.journal().len(), 1);
    let reopened = Rig::reopen(HostMode::App, rig.repository.clone()).unwrap();
    reopened.session.recover(RecoveryAnswer::Restore).unwrap();
    assert_eq!(reopened.session.snapshot().project, rig.session.snapshot().project);
}

#[test]
fn t_store_12_a_large_journal_starts_again_with_all_unsaved_work() {
    for can_restart in [true, false] {
        let rig = Rig::app();
        rig.user(vec![add_part("Saved")]).unwrap();
        rig.session.save().unwrap();
        rig.user(vec![add_part("A")]).unwrap();
        rig.user(vec![add_part("Never saved")]).unwrap();
        rig.repository.fill_journal(can_restart);
        assert_eq!(rig.session.undo(Actor::User, None).unwrap().warnings, []);
        assert_eq!(rig.repository.journal().len(), if can_restart { 1 } else { 3 });
        rig.user(vec![add_part("B")]).unwrap();
        assert_eq!(rig.repository.journal().len(), if can_restart { 2 } else { 4 });

        let reopened = Rig::reopen(HostMode::App, rig.repository.clone()).unwrap();
        reopened.session.recover(RecoveryAnswer::Restore).unwrap();
        assert_eq!(reopened.session.snapshot().project, rig.session.snapshot().project);
    }
}

#[test]
fn t_store_08_unsaved_work_is_offered_after_a_crash() {
    let first = Rig::app();
    let part = first.add_box("Base", [30.0, 20.0, 10.0]);
    first.session.save().unwrap();
    first.user(vec![resize(&part, 25.0)]).unwrap();
    first.user(vec![add_part("B")]).unwrap();
    first.session.undo(Actor::User, None).unwrap();

    let headless = Rig::reopen(HostMode::Headless, first.repository.clone()).err().unwrap();
    assert_eq!(headless.code, ErrorCode::RecoveryPending);

    let second = Rig::reopen(HostMode::App, first.repository.clone()).unwrap();
    assert_eq!(second.session.recovery(), Recovery::Available);
    assert_eq!(height(&second.session, part.part), 10.0, "it is offered, not applied");
    let before = second.fingerprint();
    assert_eq!(code(second.user(vec![add_part("C")])), ErrorCode::RecoveryPending);
    assert_eq!(code(second.session.undo(Actor::User, None)), ErrorCode::RecoveryPending);
    assert_eq!(code(second.session.save()), ErrorCode::RecoveryPending);
    assert_eq!(second.fingerprint(), before);

    second.session.recover(RecoveryAnswer::Restore).unwrap();
    assert_eq!(second.session.recovery(), Recovery::None);
    let recovered = second.session.snapshot();
    assert_eq!(recovered.project, first.session.snapshot().project);
    assert!(recovered.dirty);
    assert_eq!(height(&second.session, part.part), 25.0);
    second.user(vec![add_part("C")]).unwrap();

    let third = Rig::reopen(HostMode::App, first.repository.clone()).unwrap();
    third.session.recover(RecoveryAnswer::Restore).unwrap();
    assert_eq!(third.session.snapshot().project, second.session.snapshot().project, "recovery survives a second crash");
    third.session.save().unwrap();
    let saved = Rig::reopen(HostMode::App, first.repository.clone()).unwrap();
    assert_eq!(saved.session.recovery(), Recovery::None);
}

#[test]
fn t_store_08_unsaved_work_can_be_discarded() {
    let first = Rig::app();
    first.user(vec![add_part("A")]).unwrap();
    let second = Rig::reopen(HostMode::App, first.repository.clone()).unwrap();
    second.session.recover(RecoveryAnswer::Discard).unwrap();
    assert_eq!(second.session.recovery(), Recovery::None);
    assert!(second.repository.journal().is_empty());
    assert_eq!(second.session.snapshot().project.parts.len(), 0);
    assert!(!second.session.snapshot().dirty);
    second.user(vec![add_part("B")]).unwrap();
}

#[test]
fn t_store_08_unsaved_work_is_not_restored_over_files_that_changed_since() {
    let first = Rig::app();
    first.user(vec![add_part("A")]).unwrap();
    first.repository.change_outside("project.json");
    let rig = Rig::reopen(HostMode::App, first.repository.clone()).unwrap();
    assert_eq!(rig.session.recovery(), Recovery::Available);
    let before = rig.fingerprint();
    let refused = rig.session.recover(RecoveryAnswer::Restore).unwrap_err();
    assert_eq!(refused.code, ErrorCode::ExternalChangeConflict);
    assert_eq!(refused.details["files"][0], "project.json");
    assert_eq!(rig.fingerprint(), before, "the unsaved work stays until the user decides");
    rig.session.recover(RecoveryAnswer::Discard).unwrap();
    rig.user(vec![add_part("B")]).unwrap();
}

#[test]
fn t_store_08_unsaved_work_goes_over_changed_files_once_the_user_says_so() {
    let first = Rig::app();
    let part = first.add_box("Resized by me", [30.0, 20.0, 10.0]);
    let other = first.add_box("Renamed elsewhere", [5.0, 5.0, 5.0]);
    first.session.save().unwrap();
    first.user(vec![resize(&part, 25.0)]).unwrap();
    first.user(vec![add_part("Added by me")]).unwrap();

    let saved = from_files(&first.repository.files().unwrap()).unwrap();
    let renamed = apply(&saved, &Command::RenamePart { part: other.part, name: "Theirs".to_owned() }).unwrap();
    let theirs = apply(&renamed, &add_part("Added elsewhere")).unwrap();
    for (file, content) in to_files(&theirs) {
        first.repository.write_outside(&file, &content);
    }
    first.repository.change_outside("project.json");

    let second = Rig::reopen(HostMode::App, first.repository.clone()).unwrap();
    let on_disk = Arc::clone(&second.session.snapshot().project);
    assert_eq!(*on_disk, theirs);
    assert_eq!(code(second.session.recover(RecoveryAnswer::Restore)), ErrorCode::ExternalChangeConflict);
    second.session.recover(RecoveryAnswer::RestoreOverChanges).unwrap();
    let names =
        |rig: &Rig| rig.session.snapshot().project.parts.iter().map(|part| part.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&second), ["Resized by me", "Theirs", "Added by me", "Added elsewhere"]);
    assert_eq!(height(&second.session, part.part), 25.0);
    assert!(second.session.snapshot().dirty);
    assert_eq!(second.repository.files(), Some(to_files(&theirs)), "nothing is written before the user saves");

    second.session.undo(Actor::User, None).unwrap();
    assert_eq!(second.session.snapshot().project, on_disk, "one step goes back to what is on disk");
    second.session.redo(Actor::User, None).unwrap();
    second.user(vec![add_part("Added later")]).unwrap();

    let third = Rig::reopen(HostMode::App, first.repository.clone()).unwrap();
    assert_eq!(code(third.session.recover(RecoveryAnswer::Restore)), ErrorCode::ExternalChangeConflict);
    third.session.recover(RecoveryAnswer::RestoreOverChanges).unwrap();
    assert_eq!(third.session.snapshot().project, second.session.snapshot().project, "it survives a second crash");
    third.session.save().unwrap();
    assert_eq!(third.repository.files(), Some(to_files(&third.session.snapshot().project)));
}

#[test]
fn t_store_08_files_that_do_not_fit_the_unsaved_work_leave_everything_as_it_was() {
    let first = Rig::app();
    let part = first.add_box("Base", [30.0, 20.0, 10.0]);
    first.session.save().unwrap();
    first.user(vec![resize(&part, 25.0)]).unwrap();
    first.repository.append_journal(r#"{"project.json":"{"}"#).unwrap();
    let rig = Rig::reopen(HostMode::App, first.repository.clone()).unwrap();
    let before = rig.fingerprint();
    assert_eq!(code(rig.session.recover(RecoveryAnswer::RestoreOverChanges)), ErrorCode::CorruptFile);
    assert_eq!((rig.fingerprint(), rig.session.recovery()), (before, Recovery::Available));
}

#[test]
fn a_journal_that_cannot_be_read_just_now_is_not_called_damaged() {
    let first = Rig::app();
    first.user(vec![add_part("A")]).unwrap();
    first.repository.block_journal(true);
    let refused = Rig::reopen(HostMode::App, first.repository.clone()).err().unwrap();
    assert_eq!(refused.code, ErrorCode::Internal);
    first.repository.block_journal(false);
    let rig = Rig::reopen(HostMode::App, first.repository.clone()).unwrap();
    assert_eq!(rig.session.recovery(), Recovery::Available);
}

#[test]
fn a_damaged_journal_is_reported_and_stays_until_the_user_discards_it() {
    let first = Rig::app();
    first.user(vec![add_part("A")]).unwrap();
    first.repository.damage_journal();
    let headless = Rig::reopen(HostMode::Headless, first.repository.clone()).err().unwrap();
    assert_eq!(headless.code, ErrorCode::RecoveryPending);

    let rig = Rig::reopen(HostMode::App, first.repository.clone()).unwrap();
    assert_eq!(rig.session.recovery(), Recovery::Damaged);
    for answer in [RecoveryAnswer::Restore, RecoveryAnswer::RestoreOverChanges] {
        assert_eq!(code(rig.session.recover(answer)), ErrorCode::CorruptFile);
    }
    let outcome = rig.user(vec![add_part("B")]).unwrap();
    assert_eq!(outcome.warnings, [Warning::RecoveryUnavailable]);
    assert_eq!(code(rig.session.save()), ErrorCode::RecoveryPending, "saving would clear it silently");
    assert_eq!(rig.repository.journal().len(), 1);

    assert!(rig.session.snapshot().unprotected);
    assert_eq!(rig.session.recover(RecoveryAnswer::Discard).unwrap(), []);
    assert_eq!(rig.session.recovery(), Recovery::None);
    assert!(!rig.session.snapshot().unprotected);
    assert_eq!(rig.repository.journal().len(), 1, "the work done meanwhile is journaled at once");
    let next = Rig::reopen(HostMode::App, first.repository.clone()).unwrap();
    next.session.recover(RecoveryAnswer::Restore).unwrap();
    assert_eq!(next.session.snapshot().project, rig.session.snapshot().project);
    rig.session.save().unwrap();
}

#[test]
fn discarding_a_damaged_journal_warns_when_the_work_done_meanwhile_cannot_be_journaled() {
    let first = Rig::app();
    first.user(vec![add_part("A")]).unwrap();
    first.repository.damage_journal();
    let rig = Rig::reopen(HostMode::App, first.repository.clone()).unwrap();
    rig.user(vec![add_part("B")]).unwrap();
    rig.repository.fail_journal(true);
    assert_eq!(rig.session.recover(RecoveryAnswer::Discard).unwrap(), [Warning::RecoveryUnavailable]);
    assert_eq!(rig.session.recovery(), Recovery::None);
    assert!(rig.session.snapshot().unprotected);
}

#[test]
fn a_project_opens_without_the_geometry_worker_and_heals_once_it_is_back() {
    let first = Rig::app();
    let part = first.add_box("Base", [30.0, 20.0, 10.0]);
    first.session.save().unwrap();
    let kernel = Arc::new(FakeKernel::new());
    kernel.fail(part.sketch, KernelError::Unavailable { reason: "it is missing".to_owned() });
    let deps =
        SessionDeps { kernel: kernel.clone(), repository: first.repository.clone(), library: crate::common::library() };
    let session = Session::open(deps, HostMode::App).unwrap();
    let snapshot = session.snapshot();
    let sketch = &snapshot.parts[&part.part].features[&part.sketch];
    assert!(matches!(sketch, FeatureStatus::Failed { code: FailureCode::KernelUnavailable, .. }), "{sketch:?}");
    kernel.repair(part.sketch);
    let commands = vec![resize(&part, 12.0)];
    let change = ChangeRequest { actor: Actor::User, base_revision: None, commands, label: None };
    assert!(session.apply(change).unwrap().failures.is_empty());
    assert_eq!(height(&session, part.part), 12.0);
}

#[test]
fn t_seam_07_a_real_folder_gives_back_the_same_project() {
    let folder = tempfile::tempdir().unwrap();
    let open = |host| {
        let repository = Arc::new(FolderRepository::open(folder.path()).unwrap());
        let kernel = Arc::new(FakeKernel::new());
        Session::open(SessionDeps { kernel, repository, library: crate::common::library() }, host)
    };
    let part = allsmith_session::testing::samples::box_part("Base", [30.0, 20.0, 10.0]);
    let change = |commands| ChangeRequest { actor: Actor::User, base_revision: None, commands, label: None };
    let session = open(HostMode::App).unwrap();
    let folder_name = folder.path().file_name().unwrap().to_string_lossy().into_owned();
    assert_eq!(session.snapshot().project.name, folder_name);
    session.apply(change(part.commands.clone())).unwrap();
    session.save().unwrap();
    let saved = session.snapshot();
    session.apply(change(vec![resize(&part, 25.0)])).unwrap();
    let unsaved = session.snapshot();
    drop(session);

    assert_eq!(open(HostMode::Headless).err().unwrap().code, ErrorCode::RecoveryPending);
    let session = open(HostMode::App).unwrap();
    assert_eq!((&session.snapshot().project, &session.snapshot().parts), (&saved.project, &saved.parts));
    session.recover(RecoveryAnswer::Restore).unwrap();
    assert_eq!((&session.snapshot().project, &session.snapshot().parts), (&unsaved.project, &unsaved.parts));
    session.save().unwrap();
    drop(session);

    let session = open(HostMode::Headless).unwrap();
    assert_eq!(session.snapshot().project, unsaved.project);
    let file = folder.path().join(format!("parts/{}.json", part.part));
    fs::write(&file, fs::read_to_string(&file).unwrap().replace("Base", "Edited")).unwrap();
    let error = session.apply(change(vec![add_part("B")])).unwrap_err();
    assert_eq!(error.code, ErrorCode::ExternalChangeConflict);
    assert_eq!(error.details["files"][0], format!("parts/{}.json", part.part));
    drop(session);

    fs::write(&file, "{").unwrap();
    let error = open(HostMode::App).err().unwrap();
    assert_eq!(
        (error.code, &error.details["file"]),
        (ErrorCode::CorruptFile, &format!("parts/{}.json", part.part).into())
    );
}
