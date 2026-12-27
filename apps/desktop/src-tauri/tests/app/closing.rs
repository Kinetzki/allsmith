//! Closing the window, with Tauri's event loop running.

use std::{
    path::Path,
    sync::{
        Arc, Mutex,
        mpsc::{Receiver, channel},
    },
    thread,
    time::Duration,
};

use allsmith_desktop_lib::{
    app::on_run_event,
    events::{CLOSE_CANCELLED, CLOSE_REQUESTED},
    project::Connect,
    state::Desktop,
    window::{Answer, Ask, window_is_asking},
};
use allsmith_doc_model::Command;
use allsmith_project_store::{FolderRepository, StoreError};
use allsmith_routing_jobs::testing::endless;
use allsmith_session::{Actor, ChangeRequest, testing::FakeKernel, testing::samples::box_part};
use allsmith_simulation_jobs::JobState;
use allsmith_simulator_client::testing::FakeSimulator;
use tauri::{AppHandle, Listener, Manager, RunEvent, WebviewWindow, test::MockRuntime};
use tempfile::TempDir;

use crate::{
    routing::{TRACK, begin, saved_tracks, two_resistors},
    simulation::{SOON, divider, started_by},
    support::{after_a_crash, build, on_disk, on_disk_with},
};

/// The mocked event loop handles one message a second.
const PATIENCE: Duration = Duration::from_secs(10);
const NOTHING_HAPPENS: Duration = Duration::from_secs(3);

/// What a user has in front of them while the app runs.
struct Desk {
    window: WebviewWindow<MockRuntime>,
    desktop: Arc<Desktop>,
    asked: Receiver<()>,
    stays: Receiver<()>,
    ended: Receiver<()>,
}

/// Ends the event loop even when a check fails, so that the test fails instead of hanging.
impl Drop for Desk {
    fn drop(&mut self) {
        let _ = self.window.destroy();
    }
}

impl Desk {
    fn new(
        app: &AppHandle<MockRuntime>,
        window: WebviewWindow<MockRuntime>,
        asked: Receiver<()>,
        stays: Receiver<()>,
        ended: Receiver<()>,
        folder: &Path,
    ) -> Self {
        let desktop = Arc::clone(&app.state::<Arc<Desktop>>());
        desktop.open_project(folder, false).unwrap();
        Self { window, desktop, asked, stays, ended }
    }

    fn change(&self, name: &str) {
        let commands = vec![Command::RenameProject { name: name.to_owned() }];
        let request = ChangeRequest { actor: Actor::User, base_revision: None, commands, label: None };
        self.desktop.projects.session().unwrap().apply(request).unwrap();
    }

    fn is_asked(&self) -> bool {
        self.window.close().unwrap();
        self.asked.recv_timeout(NOTHING_HAPPENS).is_ok()
    }
}

/// Runs the app until its window is closed, while `user` works with it.
fn run(folder: &Path, connect: Connect, user: impl FnOnce(&Desk) + Send + 'static) {
    run_with(Box::new(|_, _| Answer::Cancel), folder, connect, user);
}

/// The web view of these tests never says that it asks, so the app does it after a while.
fn run_with(answer: Ask<MockRuntime>, folder: &Path, connect: Connect, user: impl FnOnce(&Desk) + Send + 'static) {
    let disk = TempDir::new().unwrap();
    let (app, window) = build(&disk, connect, endless(TRACK), FakeSimulator::endless(), answer);
    let (ask, asked) = channel();
    app.listen_any(CLOSE_REQUESTED, move |_| ask.send(()).unwrap());
    let (stay, stays) = channel();
    app.listen_any(CLOSE_CANCELLED, move |_| {
        // Most users have left by then.
        let _ = stay.send(());
    });
    let (end, ended) = channel();
    let (ready, is_ready) = channel();
    let (handle, folder) = (app.handle().clone(), folder.to_owned());
    let user = thread::spawn(move || {
        is_ready.recv_timeout(PATIENCE).unwrap();
        user(&Desk::new(&handle, window, asked, stays, ended, &folder));
    });
    app.run(move |app, event| {
        on_run_event(app, &event);
        match event {
            RunEvent::Ready => ready.send(()).unwrap(),
            RunEvent::Exit => {
                let _ = end.send(());
            }
            _ => {}
        }
    });
    user.join().unwrap();
}

/// Why the app did not do what the previous answer asked for, once for each question.
type Told = Arc<Mutex<Vec<Option<String>>>>;

fn answers<const N: usize>(answers: [Answer; N]) -> (Ask<MockRuntime>, Told) {
    let told = Told::default();
    let log = Arc::clone(&told);
    let answers = Mutex::new(answers.into_iter());
    let ask = move |_: &AppHandle<MockRuntime>, refusal: Option<&str>| {
        log.lock().unwrap().push(refusal.map(str::to_owned));
        answers.lock().unwrap().next().unwrap_or(Answer::Cancel)
    };
    (Box::new(ask), told)
}

fn saved_name(folder: &Path) -> Option<String> {
    let text = std::fs::read_to_string(folder.join("project.json")).ok()?;
    let project: serde_json::Value = serde_json::from_str(&text).unwrap();
    project["name"].as_str().map(str::to_owned)
}

fn has_unsaved_work(folder: &Path) -> bool {
    let copy = after_a_crash(folder);
    let repository = on_disk()(copy.path()).unwrap().repository;
    repository.load().unwrap();
    match repository.read_journal() {
        Ok(entries) => !entries.is_empty(),
        Err(StoreError::ExternalChange { .. }) => true,
        Err(error) => panic!("{error:?}"),
    }
}

#[test]
#[ignore = "slow"]
fn t_shell_04_a_window_without_unsaved_work_closes_at_once_and_frees_the_folder() {
    let folder = TempDir::new().unwrap();
    run(folder.path(), on_disk(), |desk| {
        desk.change("Saved");
        desk.desktop.projects.session().unwrap().save().unwrap();
        assert!(!desk.is_asked());
    });
    assert_eq!(saved_name(folder.path()).as_deref(), Some("Saved"));
    FolderRepository::open(folder.path()).unwrap();
}

#[test]
#[ignore = "slow"]
fn t_shell_04_unsaved_work_keeps_the_window_open_until_the_user_answers() {
    let folder = TempDir::new().unwrap();
    run(folder.path(), on_disk(), |desk| {
        desk.change("Unsaved");
        assert!(desk.is_asked());
        assert!(desk.is_asked(), "cancelling only means that nothing happened");
        assert!(desk.desktop.projects.is_dirty());
        desk.desktop.projects.session().unwrap().save().unwrap();
        assert!(!desk.is_asked());
    });
    assert_eq!(saved_name(folder.path()).as_deref(), Some("Unsaved"));
    assert!(!has_unsaved_work(folder.path()));
}

#[test]
#[ignore = "slow"]
fn t_shell_04_a_first_change_that_is_still_being_built_counts_as_unsaved_work() {
    let folder = TempDir::new().unwrap();
    let kernel = Arc::new(FakeKernel::new());
    run(folder.path(), on_disk_with(Arc::clone(&kernel)), move |desk| {
        let build = kernel.hold_next_build();
        let session = desk.desktop.projects.session().unwrap();
        let commands = box_part("Base", [30.0, 20.0, 10.0]).commands;
        let request = ChangeRequest { actor: Actor::User, base_revision: None, commands, label: None };
        let change = thread::spawn(move || session.apply(request));
        build.wait();
        assert!(desk.is_asked());
        build.release();
        change.join().unwrap().unwrap();
        desk.desktop.projects.session().unwrap().save().unwrap();
        assert!(!desk.is_asked());
    });
    assert!(!has_unsaved_work(folder.path()));
}

#[test]
#[ignore = "slow"]
fn t_shell_04_the_app_asks_once_when_the_web_view_does_not() {
    for (answer, expected) in [(Answer::Save, "Unsaved"), (Answer::Discard, "Saved")] {
        let folder = TempDir::new().unwrap();
        let (ask, told) = answers([answer]);
        run_with(ask, folder.path(), on_disk(), |desk| {
            desk.change("Saved");
            desk.desktop.projects.session().unwrap().save().unwrap();
            desk.change("Unsaved");
            assert!(desk.is_asked() && desk.is_asked());
            desk.ended.recv_timeout(PATIENCE).expect("the answer closes the window");
        });
        assert_eq!(*told.lock().unwrap(), [None]);
        assert_eq!(saved_name(folder.path()).as_deref(), Some(expected));
        assert!(!has_unsaved_work(folder.path()));
    }
}

#[test]
#[ignore = "slow"]
fn t_shell_07_a_window_is_not_closed_over_a_running_router_without_an_answer() {
    for (answer, expected) in [(Answer::Save, 1), (Answer::Discard, 0)] {
        let folder = TempDir::new().unwrap();
        let (ask, told) = answers([answer]);
        run_with(ask, folder.path(), on_disk(), |desk| {
            let project = desk.desktop.projects.opened().unwrap();
            let board = two_resistors(&project.session);
            project.session.save().unwrap();
            begin(&project, board, Actor::User);
            drop(project);
            assert!(desk.is_asked());
            desk.ended.recv_timeout(PATIENCE).expect("the answer closes the window");
        });
        assert_eq!(*told.lock().unwrap(), [None]);
        assert_eq!(saved_tracks(folder.path()), expected, "{answer:?}");
        assert!(!has_unsaved_work(folder.path()));
    }
}

#[test]
#[ignore = "slow"]
fn t_shell_21_a_window_closes_over_a_running_simulation_without_a_question() {
    let folder = TempDir::new().unwrap();
    run(folder.path(), on_disk(), |desk| {
        let project = desk.desktop.projects.opened().unwrap();
        let test = divider(&project.session);
        let job = started_by(Actor::User, &project, test);
        let simulations = Arc::clone(&project.simulations);
        assert!(desk.is_asked(), "about the circuit, which is not saved");
        assert_eq!(simulations.wait(job, Duration::ZERO).unwrap().state, JobState::Running);
        project.session.save().unwrap();
        drop(project);
        assert!(!desk.is_asked());
        assert!(matches!(simulations.wait(job, SOON).unwrap().state, JobState::Stopped { .. }));
    });
    assert!(!has_unsaved_work(folder.path()));
}

#[test]
#[ignore = "slow"]
fn t_shell_04_the_app_says_why_it_did_not_close_and_asks_again() {
    let folder = TempDir::new().unwrap();
    let (ask, told) = answers([Answer::Save, Answer::Cancel]);
    let file = folder.path().join("project.json");
    run_with(ask, folder.path(), on_disk(), move |desk| {
        desk.change("Saved");
        let session = desk.desktop.projects.session().unwrap();
        session.save().unwrap();
        desk.change("Mine");
        std::fs::write(&file, std::fs::read_to_string(&file).unwrap().replace("Saved", "Edited elsewhere")).unwrap();
        assert!(desk.is_asked());
        assert!(desk.ended.recv_timeout(PATIENCE).is_err(), "cancelling keeps the window");
        assert_eq!(desk.stays.try_iter().count(), 1, "and the web view need not ask any more");
        let reason = session.save().unwrap_err().message;
        assert_eq!(*told.lock().unwrap(), [None, Some(reason)]);
        assert!(desk.desktop.projects.is_dirty());
    });
    assert_eq!(saved_name(folder.path()).as_deref(), Some("Edited elsewhere"));
    assert!(has_unsaved_work(folder.path()));
}

#[test]
#[ignore = "slow"]
fn t_shell_04_the_app_leaves_the_question_to_a_web_view_that_asks() {
    let folder = TempDir::new().unwrap();
    let (ask, told) = answers([Answer::Discard]);
    run_with(ask, folder.path(), on_disk(), |desk| {
        desk.change("Unsaved");
        assert!(desk.is_asked());
        window_is_asking(desk.window.app_handle().clone());
        assert!(desk.ended.recv_timeout(PATIENCE).is_err());
    });
    assert!(told.lock().unwrap().is_empty());
}

#[test]
#[ignore = "slow"]
fn t_shell_04_discarded_work_is_gone_for_good() {
    let folder = TempDir::new().unwrap();
    run(folder.path(), on_disk(), |desk| {
        desk.change("Kept");
        desk.desktop.projects.session().unwrap().save().unwrap();
        desk.change("Discarded");
        assert_eq!(desk.desktop.projects.close(false).unwrap_err().message, "the open project has unsaved changes");
        desk.desktop.projects.close(true).unwrap();
        assert!(!desk.is_asked());
    });
    assert_eq!(saved_name(folder.path()).as_deref(), Some("Kept"));
    assert!(!has_unsaved_work(folder.path()));
}

#[test]
#[ignore = "slow"]
fn t_shell_04_work_that_arrives_while_the_app_ends_is_kept_for_the_next_start() {
    let folder = TempDir::new().unwrap();
    run(folder.path(), on_disk(), |desk| {
        desk.change("Too late");
        desk.window.destroy().unwrap();
    });
    assert_eq!(saved_name(folder.path()), None);
    assert!(has_unsaved_work(folder.path()));
}
