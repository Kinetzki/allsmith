//! The automatic router in the window.

use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use allsmith_desktop_lib::project::OpenProject;
use allsmith_doc_model::BoardId;
use allsmith_electronics_model::testing::Sample;
use allsmith_routing_jobs::{RouteRequest, testing::endless};
use allsmith_session::{Actor, ChangeRequest, Session, testing::samples::electronics};
use serde_json::{Value, json};

use crate::support::{Window, on_disk};

const SOON: Duration = Duration::from_secs(20);

/// Straight from R1.2 to R2.1, counted from the middle of the board.
pub const TRACK: &str = "(wire (path L1 2000 -141750 0 -58250 0))";

/// R1 and R2, 10 mm apart, with one connection to lay.
pub fn two_resistors(session: &Session) -> BoardId {
    let sample = Sample::new().with("R", &["R1", "R2"]).connect("A", &[("R1", "2"), ("R2", "1")]);
    let board = sample.board();
    let id = board.id;
    let commands = electronics(&sample, board);
    session.apply(ChangeRequest { actor: Actor::User, base_revision: None, commands, label: None }).unwrap();
    id
}

/// Until the router has finished its first round and is busy with the second one.
pub fn begin(project: &OpenProject, board: BoardId, actor: Actor) {
    let base_revision = Some(project.session.snapshot().revision);
    project.jobs.start(RouteRequest { actor, base_revision, board, nets: None }).unwrap();
    wait_until(|| project.jobs.report().unwrap().rounds == 1);
}

fn wait_until(is_so: impl Fn() -> bool) {
    let begun = Instant::now();
    while !is_so() {
        assert!(begun.elapsed() < SOON, "it did not happen in time");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// On the only board of the project.
pub fn saved_tracks(folder: &Path) -> usize {
    let boards: Vec<_> = std::fs::read_dir(folder.join("boards")).unwrap().map(Result::unwrap).collect();
    assert_eq!(boards.len(), 1);
    let board: Value = serde_json::from_slice(&std::fs::read(boards[0].path()).unwrap()).unwrap();
    board["tracks"].as_array().map_or(0, Vec::len)
}

/// A saved project with the two resistors, and an empty one beside it.
struct Desk {
    window: Window,
    folder: PathBuf,
    other: PathBuf,
    board: BoardId,
}

impl Desk {
    fn new() -> Self {
        let mut folders = Vec::new();
        let connect = |disk: &Path| {
            folders = ["Divider", "Other"].map(|name| disk.join(name)).to_vec();
            folders.iter().for_each(|folder| std::fs::create_dir(folder).unwrap());
            (on_disk(), folders.clone())
        };
        let window = Window::routed_by(endless(TRACK), connect, true);
        let [folder, other] = folders.try_into().unwrap();
        window.open(&folder);
        let board = two_resistors(&window.session());
        window.call("project_save", json!({}));
        Self { window, folder, other, board }
    }

    /// Leaves the project while the router is in its second round.
    fn routing() -> Self {
        let desk = Self::new();
        begin(&desk.window.desktop().projects.opened().unwrap(), desk.board, Actor::User);
        desk
    }

    fn is_running(&self) -> bool {
        self.window.call("routing_report", json!({}))["state"] == "running"
    }

    fn open_other(&self, discard: bool) -> Value {
        json!({ "folder": self.other, "discard": discard })
    }
}

#[test]
fn t_seam_45_the_window_starts_and_stops_the_router_and_hears_of_its_progress() {
    let desk = Desk::new();
    let window = &desk.window;
    assert_eq!(window.call("routing_report", json!({})), Value::Null);
    let heard = window.heard("routing");
    let started = window.call("routing_start", json!({ "board": desk.board, "nets": null }));
    assert_eq!((&started["state"], &started["actor"]), (&json!("running"), &json!("user")));
    let busy = window.refusal("routing_start", json!({ "board": desk.board, "nets": ["A"] }));
    assert_eq!((&busy["code"], &busy["details"]["job"]), (&json!("ROUTER_BUSY"), &started["job"]));
    wait_until(|| heard.lock().unwrap().iter().any(|report| report["rounds"] == 1));

    let done = window.call("routing_stop", json!({}));
    assert_eq!((&done["job"], &done["state"], &done["tracks"]), (&started["job"], &json!("done"), &json!(1)));
    assert_eq!(heard.lock().unwrap().last(), Some(&done));
    let shown = window.call("query_snapshot", json!({ "known": null }));
    assert_eq!(shown["snapshot"]["undo"], json!({ "label": "Route board", "actor": "user" }));
    assert_eq!(window.call("routing_stop", json!({})), done, "there is nothing left to stop");
}

#[test]
fn t_shell_07_another_project_is_not_opened_over_a_running_router_without_an_answer() {
    let desk = Desk::routing();
    let refusal = desk.window.refusal("project_open_recent", desk.open_other(false));
    assert_eq!(refusal["code"], "UNSAVED_WORK");
    assert!(desk.is_running(), "whoever cancels loses nothing");

    let stopped = desk.window.call("routing_stop", json!({}));
    assert_eq!(stopped["state"], "done");
    desk.window.call("project_save", json!({}));
    desk.window.call("project_open_recent", desk.open_other(false));
    assert_eq!(saved_tracks(&desk.folder), 1);

    let desk = Desk::routing();
    desk.window.call("project_open_recent", desk.open_other(true));
    assert_eq!(saved_tracks(&desk.folder), 0);
    assert_eq!(desk.window.call("routing_report", json!({})), Value::Null, "the other project has no job");
}

#[test]
fn t_shell_07_a_project_that_is_read_again_gives_up_its_router() {
    let desk = Desk::routing();
    desk.window.call("project_reload", json!({}));
    assert_eq!(desk.window.call("routing_report", json!({})), Value::Null);
    let state = desk.window.session().view().board(desk.board).unwrap();
    assert!(state.board.tracks.is_empty());
    let motion = json!({ "around": [0.0, 0.0], "by": [1.0, 0.0] });
    let item = format!("component:{}", state.board.placements[0].component);
    let request = json!({ "board": desk.board, "items": [item], "motion": motion, "label": null });
    desk.window.call("change_move", request);
}

#[test]
fn t_shell_07_t_route_08_switching_agents_off_stops_their_router_only() {
    let moment = Duration::from_millis(50);
    for (actor, longest, expected) in [(Actor::Agent, SOON, "done"), (Actor::User, moment, "running")] {
        let desk = Desk::new();
        let project = desk.window.desktop().projects.opened().unwrap();
        begin(&project, desk.board, actor);
        desk.window.call("agent_set_enabled", json!({ "enabled": false }));
        let job = project.jobs.report().unwrap().job;
        project.jobs.wait(job, longest).unwrap();
        assert_eq!(desk.window.call("routing_report", json!({}))["state"], expected);
    }
}
