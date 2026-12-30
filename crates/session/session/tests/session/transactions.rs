use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::mpsc,
    time::Duration,
};

use allsmith_doc_model::{AssemblyId, Command, DrawingId, Instance, InstanceId, Member, Sheet, Transform};
use allsmith_session::{Actor, ErrorCode, HostMode, SessionError, SessionEvent};

use crate::common::{Rig, add_part, code, resize};

#[test]
fn t_session_09_a_transaction_applies_as_one_step_or_not_at_all() {
    let rig = Rig::app();
    let part = rig.add_box("Base", [30.0, 20.0, 10.0]);
    let base = rig.revision();
    let before = rig.fingerprint();

    let refused = rig.session.transaction(Actor::Agent, Some(base), "Script", |transaction| {
        transaction.apply(vec![add_part("A")])?;
        transaction.apply(vec![resize(&part, -1.0)])
    });
    assert_eq!(code(refused), ErrorCode::InvalidArgs);
    let given_up = rig.session.transaction(Actor::Agent, Some(base), "Script", |transaction| {
        transaction.apply(vec![add_part("A")])?;
        Err::<(), _>(SessionError::new(ErrorCode::Internal, "the script failed"))
    });
    assert_eq!(code(given_up), ErrorCode::Internal);
    assert_eq!(rig.fingerprint(), before);

    let (seen, outcome) = rig
        .session
        .transaction(Actor::Agent, Some(base), "Script", |transaction| {
            let first = transaction.apply(vec![add_part("A")])?;
            assert_eq!(first.revision, base, "nothing is committed yet");
            transaction.apply(vec![resize(&part, 25.0)])?;
            assert_eq!(rig.session.snapshot().project.parts.len(), 1, "others do not see it");
            assert_eq!(rig.session.view().topology(part.part)?.bodies[0].bounds_max[2], 10.0);
            assert_eq!(transaction.view().topology(part.part)?.bodies[0].bounds_max[2], 25.0);
            assert_eq!(transaction.view().bodies(part.part)?.len(), 1);
            Ok(transaction.view().snapshot())
        })
        .unwrap();
    assert_eq!((seen.revision, seen.project.parts.len()), (base, 2));
    assert_eq!(outcome.revision, base + 1);
    assert_eq!(outcome.changed.len(), 2);
    let after = rig.session.snapshot();
    assert_eq!(after.undo.as_ref().unwrap().label, "Script");
    assert_eq!(after.project, seen.project);
    rig.session.undo(Actor::User, None).unwrap();
    assert_eq!(rig.session.snapshot().project.parts.len(), 1, "one undo takes all of it back");
}

#[test]
fn t_session_09_queries_see_the_uncommitted_changes() {
    let rig = Rig::app();
    let part = rig.add_box("Cube", [10.0, 10.0, 10.0]);
    let (assembly, drawing) = (AssemblyId::new(), DrawingId::new());
    let instance = |x: f64| Instance {
        id: InstanceId::new(),
        member: Member::Part(part.part),
        name: String::new(),
        placement: Transform { translation: [x, 0.0, 0.0], ..Transform::IDENTITY },
        grounded: true,
    };
    let refused = rig.session.transaction(Actor::Agent, Some(rig.revision()), "Script", |transaction| {
        transaction.apply(vec![
            Command::AddAssembly { id: assembly, name: "Pair".to_owned() },
            Command::AddInstance { assembly, instance: instance(0.0) },
            Command::AddInstance { assembly, instance: instance(7.5) },
            Command::AddDrawing { id: drawing, name: "Sheet".to_owned(), sheet: Sheet::default() },
        ])?;
        assert_eq!(transaction.view().bill_of_materials(assembly)?[0].quantity, 2);
        assert_eq!(transaction.view().interference(assembly, 0.0)?.overlaps[0].volume, 250.0);
        assert!(transaction.view().render_drawing(drawing)?.views.is_empty());
        assert_eq!(code(rig.session.view().interference(assembly, 0.0)), ErrorCode::NotFound, "others do not see it");
        rig.session.cancel_transaction();
        assert_eq!(code(transaction.view().interference(assembly, 0.0)), ErrorCode::Cancelled);
        assert_eq!(code(transaction.view().render_drawing(drawing)), ErrorCode::Cancelled);
        Ok(())
    });
    assert_eq!(code(refused), ErrorCode::Cancelled);
}

#[test]
fn a_transaction_that_only_reads_makes_no_step() {
    let rig = Rig::new(HostMode::Headless);
    let before = rig.fingerprint();
    let (parts, outcome) = rig
        .session
        .transaction(Actor::Agent, rig.base(), "Look", |transaction| Ok(transaction.view().snapshot().parts.len()))
        .unwrap();
    assert_eq!((parts, outcome.revision, outcome.changed.len()), (0, rig.revision(), 0));
    assert_eq!((rig.fingerprint(), rig.repository.saves()), (before, 0));
}

#[test]
fn t_script_09_a_cancelled_transaction_rolls_back() {
    let rig = Rig::app();
    let base = rig.revision();
    let before = rig.fingerprint();
    let cancelled = rig.session.transaction(Actor::Agent, Some(base), "Script", |transaction| {
        transaction.apply(vec![add_part("A")])?;
        rig.session.cancel_transaction();
        assert!(transaction.is_cancelled());
        transaction.apply(vec![add_part("B")])
    });
    assert_eq!(code(cancelled), ErrorCode::Cancelled);
    let too_late = rig.session.transaction(Actor::Agent, Some(base), "Script", |transaction| {
        transaction.apply(vec![add_part("A")])?;
        rig.session.cancel_transaction();
        Ok(())
    });
    assert_eq!(code(too_late), ErrorCode::Cancelled, "even when the body ignores it");
    assert_eq!(rig.fingerprint(), before);
    rig.session.cancel_transaction();
    let next = rig.session.transaction(Actor::Agent, Some(base), "Script", |t| t.apply(vec![add_part("A")]));
    assert_eq!(next.unwrap().1.revision, base + 1, "a cancel does not reach later transactions");
}

#[test]
fn t_script_09_edits_wait_for_a_running_transaction_but_reads_do_not() {
    let rig = Rig::app();
    let base = rig.revision();
    let (started, is_started) = mpsc::channel();
    let (edited, is_edited) = mpsc::channel();
    std::thread::scope(|scope| {
        let rig = &rig;
        scope.spawn(move || {
            is_started.recv().unwrap();
            rig.user(vec![add_part("User")]).unwrap();
            edited.send(()).unwrap();
        });
        let script = rig.session.transaction(Actor::Agent, Some(base), "Script", |transaction| {
            started.send(()).unwrap();
            transaction.apply(vec![add_part("Agent")])?;
            assert!(is_edited.recv_timeout(Duration::from_millis(100)).is_err(), "the edit waits");
            let (read, is_read) = mpsc::channel();
            scope.spawn(move || read.send(rig.session.snapshot().revision).unwrap());
            assert_eq!(is_read.recv_timeout(Duration::from_secs(5)), Ok(base));
            Ok(())
        });
        assert_eq!(script.unwrap().1.revision, base + 1);
        is_edited.recv_timeout(Duration::from_secs(5)).unwrap();
    });
    let names: Vec<_> = rig.session.snapshot().project.parts.iter().map(|part| part.name.clone()).collect();
    assert_eq!(names, ["Agent", "User"]);
}

#[test]
fn a_panic_in_a_transaction_does_not_break_the_session() {
    let rig = Rig::app();
    let base = rig.revision();
    let events = rig.events();
    let before = rig.fingerprint();
    let panicked = catch_unwind(AssertUnwindSafe(|| {
        rig.session.transaction::<()>(Actor::Agent, Some(base), "Script", |transaction| {
            transaction.apply(vec![add_part("A")])?;
            panic!("the script host broke")
        })
    }));
    assert!(panicked.is_err());
    assert_eq!(rig.fingerprint(), before);
    let started = SessionEvent::TransactionStarted { actor: Actor::Agent, label: "Script".into() };
    assert_eq!(*events.lock().unwrap(), [started, SessionEvent::TransactionEnded]);
    assert_eq!(rig.user(vec![add_part("B")]).unwrap().revision, base + 1);
}
