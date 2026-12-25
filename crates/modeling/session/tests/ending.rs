//! Closing the project and locking agents out, also while a change is still being built.

mod common;

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use allsmith_session::{
    Actor, ChangeRequest, ErrorCode, ExportFormat, ExportRequest, ExportTarget, HostMode, Session, SessionDeps,
    testing::{FakeKernel, MemoryRepository, samples::box_part},
};
use common::{Rig, add_part, code, library, resize};

/// Runs `meanwhile` while a box from `actor` is being built, and returns what became of the box.
fn during_a_change(
    repository: &Arc<MemoryRepository>,
    actor: Actor,
    meanwhile: impl FnOnce(&Session),
) -> (Session, Result<u64, ErrorCode>) {
    let kernel = Arc::new(FakeKernel::new());
    let build = kernel.hold_next_build();
    let deps = SessionDeps { kernel, repository: repository.clone(), library: library() };
    let session = Session::open(deps, HostMode::App).unwrap();
    let base_revision = Some(session.snapshot().revision);
    let commands = box_part("Base", [30.0, 20.0, 10.0]).commands;
    let result = std::thread::scope(|scope| {
        let change = scope.spawn(|| session.apply(ChangeRequest { actor, base_revision, commands, label: None }));
        build.wait();
        meanwhile(&session);
        build.release();
        change.join().unwrap()
    });
    (session, result.map(|outcome| outcome.revision).map_err(|error| error.code))
}

#[test]
fn t_shell_04_discarded_work_does_not_come_back_with_a_change_that_was_still_being_built() {
    let repository = Arc::new(MemoryRepository::new());
    let (session, result) = during_a_change(&repository, Actor::Agent, |session| {
        assert!(session.has_unsaved_work(), "a first change counts although nothing is dirty yet");
        session.close(true).unwrap();
    });
    assert_eq!(result, Err(ErrorCode::Cancelled));
    assert!(repository.journal().is_empty());
    assert!(session.snapshot().project.parts.is_empty());
    let change = ChangeRequest { actor: Actor::User, base_revision: None, commands: vec![add_part("A")], label: None };
    assert_eq!(code(session.apply(change)), ErrorCode::Cancelled);
    assert_eq!(code(session.save()), ErrorCode::Cancelled);
    assert_eq!(code(session.undo(Actor::User, None)), ErrorCode::Cancelled);
    assert_eq!(repository.files(), None);
}

#[test]
fn t_shell_04_a_closed_project_keeps_its_unsaved_work_unless_told_to_discard_it() {
    let rig = Rig::app();
    rig.user(vec![add_part("A")]).unwrap();
    rig.session.close(false).unwrap();
    assert_eq!(rig.repository.journal().len(), 1);

    let rig = Rig::app();
    rig.user(vec![add_part("A")]).unwrap();
    rig.repository.block_journal(true);
    assert_eq!(code(rig.session.close(true)), ErrorCode::SaveFailed);
    rig.repository.block_journal(false);
    rig.user(vec![add_part("B")]).unwrap();
    rig.session.close(true).unwrap();
    assert!(rig.repository.journal().is_empty());
}

#[test]
fn t_shell_04_closing_does_not_throw_away_what_an_earlier_run_left() {
    let first = Rig::app();
    first.user(vec![add_part("A")]).unwrap();
    let second = Rig::reopen(HostMode::App, first.repository.clone()).unwrap();
    second.session.close(true).unwrap();
    assert_eq!(first.repository.journal().len(), 1, "the user was not asked about that work");

    first.repository.damage_journal();
    let third = Rig::reopen(HostMode::App, first.repository.clone()).unwrap();
    third.user(vec![add_part("B")]).unwrap();
    third.session.close(true).unwrap();
    assert_eq!(first.repository.journal().len(), 1);
}

#[test]
fn t_shell_03_agents_that_are_locked_out_change_nothing_any_more() {
    let repository = Arc::new(MemoryRepository::new());
    let (session, result) = during_a_change(&repository, Actor::Agent, |session| session.admit_agents(false));
    assert_eq!(result, Err(ErrorCode::Cancelled));
    assert!(session.snapshot().project.parts.is_empty());
    let change = |actor| {
        let base_revision = Some(session.snapshot().revision);
        session.apply(ChangeRequest { actor, base_revision, commands: vec![add_part("A")], label: None })
    };
    let script = |session: &Session| {
        let base = Some(session.snapshot().revision);
        session.transaction(Actor::Agent, base, "Script", |transaction| transaction.apply(vec![add_part("S")]))
    };
    assert_eq!(code(change(Actor::Agent)), ErrorCode::Cancelled);
    assert_eq!(code(script(&session)), ErrorCode::Cancelled);
    change(Actor::User).unwrap();
    session.admit_agents(true);
    change(Actor::Agent).unwrap();
    script(&session).unwrap();
}

#[test]
fn t_shell_03_locking_agents_out_leaves_the_users_change_alone() {
    let repository = Arc::new(MemoryRepository::new());
    let (session, result) = during_a_change(&repository, Actor::User, |session| session.admit_agents(false));
    assert_eq!(result, Ok(session.snapshot().revision));
    assert_eq!(session.snapshot().project.parts.len(), 1);
}

#[test]
fn an_agent_that_is_locked_out_writes_no_file() {
    let rig = Rig::app();
    let part = rig.add_box("Base", [30.0, 20.0, 10.0]);
    rig.session.admit_agents(false);
    let target = ExportTarget::Model(allsmith_doc_model::ModelRef::Part(part.part));
    let export = |actor| {
        let path = "a.step".into();
        let (format, overwrite, despite_problems) = (ExportFormat::Step, true, false);
        rig.session.export(ExportRequest { actor, target, format, path, overwrite, despite_problems })
    };
    assert_eq!(code(export(Actor::Agent)), ErrorCode::Cancelled);
    assert_eq!(rig.repository.export("a.step"), None);
    export(Actor::User).unwrap();
}

#[test]
fn t_script_04_a_deadline_stops_a_change_between_its_commands() {
    let rig = Rig::app();
    let part = rig.add_box("Base", [30.0, 20.0, 10.0]);
    let before = rig.fingerprint();
    rig.kernel.reset_counts();
    let late = rig.session.transaction(Actor::Agent, rig.base(), "Script", |transaction| {
        transaction.stop_at(Instant::now());
        transaction.apply(vec![resize(&part, 11.0), resize(&part, 12.0)])
    });
    assert_eq!(code(late), ErrorCode::Cancelled);
    assert_eq!((rig.kernel.calls(), rig.fingerprint()), (0, before));

    let mut ran = 0;
    let cut_off = rig.session.transaction(Actor::Agent, rig.base(), "Script", |transaction| {
        transaction.stop_at(Instant::now() + Duration::from_millis(50));
        loop {
            transaction.apply((0..20).map(|step| resize(&part, 11.0 + f64::from(step))).collect())?;
            ran += 1;
        }
        #[allow(unreachable_code)]
        Ok(())
    });
    assert_eq!(code(cut_off), ErrorCode::Cancelled);
    assert!(ran > 0);
}

#[test]
fn t_session_03_a_revision_from_an_earlier_session_is_stale() {
    let first = Rig::app();
    first.user(vec![add_part("A")]).unwrap();
    first.session.save().unwrap();
    let old = first.base();
    std::thread::sleep(Duration::from_millis(5));
    let second = Rig::reopen(HostMode::App, first.repository.clone()).unwrap();
    assert!(second.base() > old);
    assert_eq!(code(second.agent(old, vec![add_part("B")])), ErrorCode::StaleRevision);
}

#[test]
fn t_store_04_the_files_can_be_checked_before_unsaved_work_is_given_up_for_them() {
    let rig = Rig::app();
    rig.session.check_files().unwrap();
    rig.user(vec![add_part("A")]).unwrap();
    rig.session.save().unwrap();
    rig.session.check_files().unwrap();
    rig.user(vec![add_part("B")]).unwrap();
    let before = rig.fingerprint();
    rig.repository.write_outside("project.json", "{");
    assert_eq!(code(rig.session.check_files()), ErrorCode::CorruptFile);
    rig.repository.write_outside("project.json", "");
    assert_eq!(code(rig.session.check_files()), ErrorCode::CorruptFile);
    assert!(before.contains("\"dirty\":true") && rig.session.snapshot().dirty);
}
