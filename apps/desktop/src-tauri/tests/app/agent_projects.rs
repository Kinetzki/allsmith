//! Agents on the port create, open and close the projects of the app, on real folders.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, mpsc},
    thread,
    time::Duration,
};

use allsmith_agent_tools::WindowState;
use allsmith_desktop_lib::{
    agent_access::{AppWindow, WindowAnswer},
    settings::FolderKind,
};
use allsmith_kicad_format::testing::BLINKER;
use allsmith_mcp_test_client::PortClient;
use allsmith_routing_jobs::testing::endless;
use allsmith_session::Actor;
use serde_json::{Value, json};
use tauri::{Listener, Manager};

use crate::{
    port::{client, free_number},
    routing::{TRACK, begin, two_resistors},
    support::{Window, on_disk},
};

type Answers = Box<dyn FnOnce() -> bool + Send>;

/// The app with a folder for projects of agents, two projects that were open before, and an agent on the port.
struct Desk {
    window: Window,
    agent: PortClient,
    place: PathBuf,
    first: PathBuf,
    second: PathBuf,
    /// What the user is in the middle of.
    busy_with: Arc<Mutex<Option<String>>>,
    /// Runs once before the window answers, and tells whether it answers at all.
    before_answer: Arc<Mutex<Option<Answers>>>,
}

impl Desk {
    fn new() -> Self {
        let mut folders = Vec::new();
        let connect = |disk: &Path| {
            folders = ["First", "Second", "Agents"].map(|name| disk.join(name)).to_vec();
            folders.iter().for_each(|folder| fs::create_dir(folder).unwrap());
            (on_disk(), folders[..2].to_vec())
        };
        let window = Window::routed_by(endless(TRACK), connect, true);
        let [first, second, place] = folders.try_into().unwrap();
        window.desktop().use_folder(FolderKind::AgentProjects, Some(place.clone())).unwrap();
        window.call("agent_set_port_number", json!({ "number": free_number() }));
        let port = window.call("agent_set_port_enabled", json!({ "enabled": true }))["port"].take();
        let (busy_with, before_answer) = Default::default();
        let desk = Self { agent: client(&port), window, place, first, second, busy_with, before_answer };
        desk.play_the_window();
        desk
    }

    fn play_the_window(&self) {
        let window = Arc::clone(&self.window.app.state::<Arc<AppWindow>>());
        let (busy_with, before_answer) = (Arc::clone(&self.busy_with), Arc::clone(&self.before_answer));
        self.window.page.listen_any("agent-asks", move |event| {
            let asked: Value = serde_json::from_str(event.payload()).unwrap();
            let prepare = before_answer.lock().unwrap().take();
            if prepare.is_some_and(|prepare| !prepare()) {
                return;
            }
            let state = WindowState { busy_with: busy_with.lock().unwrap().clone(), ..WindowState::default() };
            window.answer(asked["number"].as_u64().unwrap(), WindowAnswer::State { state });
        });
    }

    fn call(&self, tool: &str, arguments: Value) -> Value {
        self.agent.call(tool, arguments).unwrap_or_else(|refused| panic!("{tool}: {refused}"))
    }

    /// The code of the refusal, which must have changed neither the folders nor which project is open.
    fn refused(&self, tool: &str, arguments: Value) -> Value {
        let before = (self.open_folder(), names(&self.place), names(self.window.disk.path()));
        let refused = self.agent.call(tool, arguments.clone()).err();
        let refused = refused.unwrap_or_else(|| panic!("{tool} was not refused: {arguments}"));
        assert_eq!((self.open_folder(), names(&self.place), names(self.window.disk.path())), before, "{tool}");
        refused
    }

    fn open_folder(&self) -> Option<PathBuf> {
        self.window.desktop().projects.current().map(|project| project.folder.clone())
    }

    fn change(&self, tool: &str, mut arguments: Value) -> Value {
        arguments["base_revision"] = self.call("project_info", json!({}))["revision"].clone();
        self.call(tool, arguments)
    }

    fn add_part(&self, name: &str) {
        self.change("add_part", json!({ "name": name }));
    }

    /// Everything that leads away from the open project.
    fn ways_out(&self) -> [(&'static str, Value); 4] {
        [
            ("create_project", json!({ "name": "Next" })),
            ("open_project", json!({ "project": "Second" })),
            ("reload_project", json!({})),
            ("close_project", json!({})),
        ]
    }

    /// Without its place among the projects that were open before.
    fn forget(&self, folder: &Path) {
        self.window.call("settings_forget_project", json!({ "folder": folder }));
    }

    fn known(&self) -> Vec<(String, bool)> {
        let known = self.call("list_projects", json!({}))["projects"]["first"].take();
        let known = known.as_array().unwrap().iter();
        known.map(|project| (project["name"].as_str().unwrap().to_owned(), project["is_open"] == true)).collect()
    }
}

/// Of what lies in the folder, sorted.
fn names(folder: &Path) -> Vec<String> {
    let entries = fs::read_dir(folder).unwrap();
    let mut names: Vec<_> = entries.map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    names
}

/// The names of the parts that were saved there.
fn saved_parts(folder: &Path) -> Vec<String> {
    let files = fs::read_dir(folder.join("parts")).unwrap().map(|entry| fs::read(entry.unwrap().path()).unwrap());
    let mut parts: Vec<_> = files
        .map(|file| serde_json::from_slice::<Value>(&file).unwrap()["name"].as_str().unwrap().to_owned())
        .collect();
    parts.sort();
    parts
}

/// Needs no administrator rights, unlike a symbolic link.
fn link(from: &Path, to: &Path) {
    let output = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).args([from, to]).output().unwrap();
    assert!(output.status.success(), "mklink: {}", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn t_shell_25_an_agent_creates_opens_reloads_and_closes_projects() {
    let desk = Desk::new();
    let switched = desk.window.heard("project-switched");
    let lamp = desk.place.join("Lamp");
    let listed = desk.call("list_projects", json!({}));
    assert_eq!(listed["new_projects_in"], json!(desk.place));
    assert_eq!(desk.known(), [("First".to_owned(), false), ("Second".to_owned(), false)]);

    let created = desk.call("create_project", json!({ "name": "Lamp" }));
    assert_eq!((&created["folder"], &created["recovery"]), (&json!(lamp), &json!("none")));
    let base = &created["revision"];
    desk.call("add_part", json!({ "base_revision": base, "name": "Shade" }));
    assert_eq!(desk.known()[0], ("Lamp".to_owned(), true), "now it was open before, too");
    desk.change("save_project", json!({}));

    let opened = desk.call("open_project", json!({ "project": "first" }));
    assert_eq!((opened["folder"].clone(), desk.open_folder()), (json!(desk.first), Some(desk.first.clone())));
    assert_eq!(desk.call("project_info", json!({}))["parts"], 0);
    let again = desk.call("open_project", json!({ "project": "First" }));
    assert_eq!(again["revision"], opened["revision"], "it is open already");

    let by_folder = lamp.to_str().unwrap().to_uppercase();
    let opened = desk.call("open_project", json!({ "project": by_folder }));
    assert_eq!(desk.call("project_info", json!({}))["parts"], 1);
    let reloaded = desk.call("reload_project", json!({}));
    assert!(reloaded["revision"].as_u64() > opened["revision"].as_u64());
    assert_eq!(desk.call("close_project", json!({})), json!({ "closed": true }));
    assert_eq!(switched.lock().unwrap().len(), 5, "the window hears of each of them once");

    let missing = desk.refused("project_info", json!({}));
    assert!(missing["code"] == "NO_PROJECT" && missing.to_string().contains("open_project"), "{missing}");
    for tool in ["reload_project", "close_project"] {
        assert_eq!(desk.refused(tool, json!({}))["code"], "NOT_FOUND");
    }
    assert_eq!(switched.lock().unwrap().len(), 5);
    desk.call("open_project", json!({ "project": "Lamp" }));
}

#[test]
fn t_shell_25_only_projects_from_before_and_those_in_the_folder_can_be_opened() {
    let desk = Desk::new();
    for name in ["Theirs", "Moved"] {
        desk.call("create_project", json!({ "name": name }));
        desk.change("save_project", json!({}));
    }
    desk.call("open_project", json!({ "project": "First" }));
    let [theirs, moved] = ["Theirs", "Moved"].map(|name| desk.place.join(name));
    [&theirs, &moved].into_iter().for_each(|folder| desk.forget(folder));
    let elsewhere = desk.window.disk.path().join("Elsewhere");
    fs::rename(&moved, &elsewhere).unwrap();
    link(&desk.place.join("Link"), &elsewhere);
    fs::create_dir(desk.place.join("Notes")).unwrap();
    fs::write(desk.place.join("project.json"), "{}").unwrap();

    let shown: Vec<_> = desk.known().into_iter().map(|(name, _)| name).collect();
    assert_eq!(shown, ["First", "Second", "Theirs"]);
    let out_of_reach = [
        "Notes".to_owned(),
        "Link".to_owned(),
        "Elsewhere".to_owned(),
        String::new(),
        "..".to_owned(),
        r"Theirs\..\..\Elsewhere".to_owned(),
        r"\\server\share\Theirs".to_owned(),
        elsewhere.display().to_string(),
        desk.place.join("Link").display().to_string(),
        desk.place.display().to_string(),
    ];
    for project in out_of_reach {
        assert_eq!(desk.refused("open_project", json!({ "project": project }))["code"], "NOT_FOUND", "{project}");
    }
    desk.call("open_project", json!({ "project": "Theirs" }));
    assert_eq!(desk.open_folder(), Some(theirs));
}

#[test]
fn t_shell_25_two_projects_with_one_name_are_told_apart_by_their_folders() {
    let desk = Desk::new();
    desk.call("create_project", json!({ "name": "First" }));
    desk.change("save_project", json!({}));
    let refused = desk.refused("open_project", json!({ "project": "First" }));
    assert_eq!(refused["code"], "INVALID_ARGS");
    desk.call("open_project", json!({ "project": desk.first }));
    assert_eq!(desk.open_folder(), Some(desk.first.clone()));
}

#[test]
fn t_shell_25_a_new_project_gets_its_own_folder_in_the_chosen_one() {
    let desk = Desk::new();
    fs::create_dir(desk.place.join("Taken")).unwrap();
    let wrong = ["", ".", "..", "../Out", r"a\b", "a/b", r"C:\Out", "NUL", "com1.old", "Lamp.", "Lamp:x", "a\nb"];
    for name in wrong {
        assert_eq!(desk.refused("create_project", json!({ "name": name }))["code"], "INVALID_ARGS", "{name:?}");
    }
    assert_eq!(desk.refused("create_project", json!({ "name": "Taken" }))["code"], "FILE_EXISTS");

    desk.window.call("settings_usual_folder", json!({ "kind": "agent_projects" }));
    let refused = desk.refused("create_project", json!({ "name": "Lamp" }));
    assert!(refused["code"] == "NOT_ALLOWED" && refused.to_string().contains("settings"), "{refused}");
    assert_eq!(desk.call("list_projects", json!({}))["new_projects_in"], Value::Null);
}

#[test]
fn t_shell_25_a_project_of_kicad_becomes_a_new_one_and_stays_as_it_is() {
    let desk = Desk::new();
    let old = desk.place.join("old/blinker");
    let outside = desk.window.disk.path().join("outside");
    for folder in [&old, &outside] {
        for (file, text) in BLINKER {
            fs::create_dir_all(folder.join(file).parent().unwrap()).unwrap();
            fs::write(folder.join(file), text).unwrap();
        }
    }
    link(&desk.place.join("Link"), &outside);
    let create = |name: &str, kicad: &str| json!({ "name": name, "kicad": kicad });
    for (kicad, code) in [
        ("../outside/blinker.kicad_pro", "NOT_FOUND"),
        ("Link/blinker.kicad_pro", "NOT_FOUND"),
        ("old/missing.kicad_pro", "NOT_FOUND"),
        (r"\\server\share\blinker.kicad_pro", "NOT_FOUND"),
        ("old/blinker/blinker.kicad_dru", "INVALID_ARGS"),
        ("old/blinker", "INVALID_ARGS"),
    ] {
        assert_eq!(desk.refused("create_project", create("Blinker", kicad))["code"], code, "{kicad}");
    }

    let made = desk.call("create_project", create("Blinker", "old/blinker/blinker.kicad_pro"));
    assert_eq!((&made["unsaved_changes"], &made["left_out"]["total"]), (&json!(true), &json!(5)), "{made}");
    assert_eq!(desk.call("get_board", json!({ "board": made["board"] }))["circuit"], made["circuit"]);
    assert_eq!(desk.call("project_info", json!({}))["next_undo"]["actor"], "agent");
    for (file, text) in BLINKER {
        assert_eq!(fs::read_to_string(old.join(file)).unwrap(), text);
    }

    desk.change("save_project", json!({}));
    fs::write(old.join("blinker.kicad_pcb"), "(kicad_pcb").unwrap();
    let broken = json!({ "name": "Broken", "kicad": "old/blinker/blinker.kicad_pcb" });
    let refused = desk.agent.call("create_project", broken).unwrap_err();
    assert!(refused["code"] == "KICAD_UNREADABLE" && refused.to_string().contains("empty"), "{refused}");
    assert_eq!(desk.open_folder(), Some(desk.place.join("Broken")));
}

#[test]
fn t_shell_25_nothing_happens_while_something_could_get_lost() {
    let desk = Desk::new();
    desk.window.open(&desk.first);
    let all_refused = |code: &str| {
        for (tool, arguments) in desk.ways_out() {
            assert_eq!(desk.refused(tool, arguments)["code"], code, "{tool}");
        }
    };
    desk.add_part("Unsaved");
    all_refused("UNSAVED_WORK");
    assert_eq!(desk.call("project_info", json!({}))["parts"], 1);
    desk.change("save_project", json!({}));

    *desk.busy_with.lock().unwrap() = Some("a sketch".to_owned());
    all_refused("USER_BUSY");
    let refused = desk.refused("close_project", json!({}));
    assert_eq!(refused["details"], json!({ "busy_with": "a sketch" }));
    *desk.busy_with.lock().unwrap() = None;

    let project = desk.window.desktop().projects.opened().unwrap();
    let board = two_resistors(&project.session);
    desk.change("save_project", json!({}));
    begin(&project, board, Actor::User);
    all_refused("UNSAVED_WORK");
    project.jobs.give_up();
    drop(project);
    desk.call("close_project", json!({}));
}

#[test]
fn t_shell_25_a_window_that_does_not_answer_keeps_its_project() {
    let desk = Desk::new();
    desk.window.open(&desk.first);
    *desk.before_answer.lock().unwrap() = Some(Box::new(|| false));
    assert_eq!(desk.refused("close_project", json!({}))["code"], "WINDOW_SILENT");
}

#[test]
fn t_shell_25_agents_that_are_locked_out_meanwhile_change_nothing_any_more() {
    let desk = Desk::new();
    desk.window.open(&desk.first);
    let desktop = desk.window.desktop();
    let (sender, locked_out) = mpsc::channel();
    *desk.before_answer.lock().unwrap() = Some(Box::new(move || {
        let user = Arc::clone(&desktop);
        // On a thread of its own like the user's click, because closing the port waits for the call that is running.
        thread::spawn(move || sender.send(user.set_agent_access(false).is_ok()));
        while desktop.settings.get().agent_access {
            thread::sleep(Duration::from_millis(5));
        }
        true
    }));
    let request = json!({ "name": "open_project", "arguments": { "project": "Second" } });
    let request = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": request });
    let answer = desk.agent.post(&request);
    assert!(answer.is_err() || answer.is_ok_and(|(_, body)| body.contains("NOT_ALLOWED")));
    assert!(locked_out.recv().unwrap());
    assert_eq!(desk.open_folder(), Some(desk.first.clone()));
}

#[test]
fn t_shell_25_files_that_another_program_has_changed_are_not_saved_over() {
    let desk = Desk::new();
    desk.window.open(&desk.first);
    desk.change("save_project", json!({}));
    desk.add_part("Mine");
    let file = desk.first.join("project.json");
    let theirs = fs::read_to_string(&file).unwrap().replace("First", "Theirs");
    fs::write(&file, &theirs).unwrap();
    let base = desk.call("project_info", json!({}))["revision"].clone();
    let refused = desk.refused("save_project", json!({ "base_revision": base }));
    assert!(refused["code"] == "EXTERNAL_CHANGE_CONFLICT" && refused.to_string().contains("Only the user"));
    assert_eq!(fs::read_to_string(&file).unwrap(), theirs);
    assert_eq!(desk.refused("reload_project", json!({}))["code"], "UNSAVED_WORK");

    desk.window.call("project_reload", json!({}));
    assert_eq!(desk.call("project_info", json!({}))["parts"], 0);
    fs::write(&file, theirs.replace("Theirs", "Once more")).unwrap();
    desk.call("reload_project", json!({}));
    assert_eq!(desk.call("project_info", json!({}))["name"], "Once more");
}

#[test]
fn t_seam_70_each_change_goes_to_the_project_that_is_open() {
    let desk = Desk::new();
    desk.window.open(&desk.first);
    desk.add_part("Bracket");
    desk.change("save_project", json!({}));
    let created = desk.call("create_project", json!({ "name": "Lamp" }));
    desk.add_part("Shade");
    desk.change("save_project", json!({}));
    desk.call("open_project", json!({ "project": "First" }));
    let late = json!({ "base_revision": created["revision"], "name": "Meant for the lamp" });
    assert_eq!(desk.refused("add_part", late)["code"], "STALE_REVISION");
    desk.add_part("Screw");
    desk.change("save_project", json!({}));
    desk.add_part("Never saved");

    assert_eq!(saved_parts(&desk.first), ["Bracket", "Screw"]);
    assert_eq!(saved_parts(&desk.place.join("Lamp")), ["Shade"]);
    assert_eq!(names(&desk.second), Vec::<String>::new());
}
