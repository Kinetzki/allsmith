//! The port of the app, used by a program that knows nothing but HTTP.

use std::{
    net::{Ipv4Addr, TcpListener},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU16, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use allsmith_agent_tools::{ToolDispatcher, ToolOutput};
use allsmith_attach_channel::AttachClient;
use allsmith_desktop_lib::{
    app_log::AppLog,
    settings::{PortChoice, SettingsFile},
};
use allsmith_mcp_test_client::PortClient;
use allsmith_simulator_client::testing::FakeSimulator;
use serde_json::{Value, json};
use tauri::Manager;
use tempfile::TempDir;

use crate::support::{Window, no_router, on_disk, settings_file};

const SOON: Duration = Duration::from_secs(10);
/// Ends only when it is cancelled, or after 30 seconds.
const ENDLESS: &str = "design.add_part({ name: 'Never' }); for (;;) {}";

/// The app with two projects that were open before. None is now.
struct Desk {
    window: Window,
    folders: [PathBuf; 2],
}

/// Below the numbers that Windows gives out by itself, so that it stays free until the test uses it.
pub fn free_number() -> u16 {
    static NEXT: AtomicU16 = AtomicU16::new(20_000);
    loop {
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        if !is_taken(number) {
            return number;
        }
    }
}

fn is_taken(number: u16) -> bool {
    listener(number).is_err()
}

fn listener(number: u16) -> std::io::Result<TcpListener> {
    TcpListener::bind((Ipv4Addr::LOCALHOST, number))
}

fn wait_until(is_so: impl Fn() -> bool) {
    let begun = Instant::now();
    while !is_so() {
        assert!(begun.elapsed() < SOON, "it did not happen in time");
        thread::sleep(Duration::from_millis(5));
    }
}

fn key_file(disk: &TempDir) -> PathBuf {
    disk.path().join("agent-key.txt")
}

/// Whoever writes a file of the app writes this one first, which a folder of its name prevents.
fn block(file: &Path) -> PathBuf {
    let mut temporary = file.as_os_str().to_owned();
    temporary.push(".new");
    std::fs::create_dir(&temporary).unwrap();
    temporary.into()
}

impl Desk {
    fn new() -> Self {
        let mut folders = Vec::new();
        let connect = |disk: &Path| {
            folders = ["First", "Second"].map(|name| disk.join(name)).to_vec();
            folders.iter().for_each(|folder| std::fs::create_dir(folder).unwrap());
            (on_disk(), folders.clone())
        };
        let window = Window::new(connect, true);
        Self { window, folders: folders.try_into().unwrap() }
    }

    /// With the port open.
    fn listening() -> Self {
        let desk = Self::new();
        desk.set_port(true, free_number());
        desk
    }

    fn set_port(&self, enabled: bool, number: u16) -> Value {
        self.window.call("agent_set_port_number", json!({ "number": number }));
        self.switch(enabled)
    }

    fn switch(&self, enabled: bool) -> Value {
        self.window.call("agent_set_port_enabled", json!({ "enabled": enabled }))["port"].take()
    }

    fn port(&self) -> Value {
        self.window.call("agent_status", json!({}))["port"].take()
    }

    /// With the address and the header that the settings show.
    fn client(&self) -> PortClient {
        client(&self.port())
    }

    fn open(&self, which: usize) {
        let project = json!({ "folder": self.folders[which], "discard": true });
        self.window.call("project_open_recent", project);
    }

    fn is_busy(&self) -> bool {
        self.window.desktop().projects.is_dirty()
    }

    /// What the app finds when it is started anew. This one lets its port go, as if it had ended.
    fn started_again(&self) -> Window {
        let disk = TempDir::new().unwrap();
        for file in [settings_file, key_file] {
            std::fs::copy(file(&self.window.disk), file(&disk)).unwrap();
        }
        self.window.call("agent_set_enabled", json!({ "enabled": false }));
        Window::on(disk, on_disk(), no_router(), FakeSimulator::endless())
    }
}

pub fn client(port: &Value) -> PortClient {
    let shown = |name: &str| port["connection"][name].as_str().unwrap_or_else(|| panic!("no {name}: {port}"));
    PortClient::new(shown("url"), shown("authorization"))
}

fn revision(client: &PortClient) -> Value {
    client.call("project_info", json!({})).unwrap()["revision"].clone()
}

/// The only test that lets the whole program write into a log, because that works once.
#[test]
fn t_seam_69_agents_read_the_log_and_the_state_over_port_and_pipe() {
    let desk = Desk::listening();
    desk.window.app.state::<Arc<AppLog>>().start();
    desk.open(0);
    let client = desk.client();
    client.call("get_model", json!({})).unwrap();
    let on_pipe = AttachClient::connect(&desk.folders[0]).unwrap();
    let over_pipe = |tool: &str| match on_pipe.dispatch(tool, json!({})).unwrap() {
        ToolOutput::Json { value } => value,
        ToolOutput::Image { .. } => panic!("{tool} returned a picture"),
    };
    let authorization = desk.port()["connection"]["authorization"].as_str().unwrap().to_owned();
    let (key, disk) = (authorization.trim_start_matches("Bearer "), desk.window.disk.path().to_str().unwrap());
    for log in [client.call("get_log", json!({})).unwrap(), over_pipe("get_log")] {
        let text = log.to_string();
        assert!(text.contains("get_model"), "{text}");
        assert!(!text.contains(key) && !text.contains(&disk.replace('\\', "\\\\")), "{text}");
    }
    for info in [client.call("app_info", json!({})).unwrap(), over_pipe("app_info")] {
        assert_eq!((&info["runs_in"], &info["folder"]), (&json!("app"), &json!(desk.folders[0])));
    }
}

#[test]
fn t_shell_09_the_port_is_closed_on_the_first_run_and_after_unreadable_settings() {
    let closed = PortChoice { enabled: false, number: 46464 };
    let disk = TempDir::new().unwrap();
    let file = settings_file(&disk);
    assert_eq!(SettingsFile::load(file.clone()).get().agent_port, closed);
    for older_or_damaged in [
        r#"{ "agent_access": true, "recent": [] }"#,
        r#"{ "agent_access": true, "agent_port": {} }"#,
        r#"{ "agent_port": { "enabled": "true" } }"#,
        r#"{ "agent_port": { "enabled": true, "number": 70000 } }"#,
        "{",
    ] {
        std::fs::write(&file, older_or_damaged).unwrap();
        assert_eq!(SettingsFile::load(file.clone()).get().agent_port, closed, "{older_or_damaged}");
    }

    let desk = Desk::new();
    let shown = json!({ "enabled": false, "number": 46464, "error": null, "connection": null });
    assert_eq!(desk.port(), shown);
    assert!(!key_file(&desk.window.disk).exists(), "nobody needs a key yet");
}

#[test]
fn t_shell_09_the_port_is_open_only_while_both_switches_are_on() {
    let desk = Desk::new();
    let number = free_number();
    for [access, port] in [[true, true], [false, true], [false, false], [true, false], [true, true], [true, false]] {
        desk.window.call("agent_set_enabled", json!({ "enabled": access }));
        let status = desk.set_port(port, number);
        assert_eq!(status["enabled"], port, "shows what the user has chosen");
        let is_open = access && port;
        assert_eq!(!status["connection"].is_null(), is_open, "{access} {port}");
        assert_eq!(is_taken(number), is_open, "{access} {port}");
        let saved = SettingsFile::load(settings_file(&desk.window.disk)).get();
        assert_eq!((saved.agent_access, saved.agent_port), (access, PortChoice { enabled: port, number }));
    }
    desk.set_port(true, number);
    desk.window.call("agent_set_enabled", json!({ "enabled": false }));
    assert!(!is_taken(number));
    let status = desk.window.call("agent_set_enabled", json!({ "enabled": true }));
    assert!(is_taken(number) && status["port"]["connection"]["url"] == format!("http://127.0.0.1:{number}/mcp"));
}

#[test]
fn t_shell_09_the_next_start_opens_the_port_without_a_project() {
    let desk = Desk::listening();
    let number = desk.port()["number"].clone();
    let again = desk.started_again();
    let status = again.call("agent_status", json!({}));
    assert_eq!((&status["port"]["number"], &status["listening"]), (&number, &json!(false)));
    let offered = client(&status["port"]).request("tools/list", json!({}));
    assert!(offered["result"]["tools"].as_array().unwrap().len() > 30, "{offered}");
}

#[test]
fn t_shell_09_another_number_moves_the_port() {
    let desk = Desk::listening();
    let before = desk.client();
    let number = free_number();
    let moved = desk.window.call("agent_set_port_number", json!({ "number": number }))["port"].take();
    assert_eq!(moved["connection"]["url"], format!("http://127.0.0.1:{number}/mcp"));
    assert!(before.post(&json!({})).is_err(), "somebody still answers under the old number");
    client(&moved).request("tools/list", json!({}));

    for wrong in [0_u32, 80, 1023, 65_536, u32::MAX] {
        let error = desk.window.refusal("agent_set_port_number", json!({ "number": wrong }));
        assert_eq!(error["code"], "INVALID_ARGS", "{wrong}");
        assert_eq!(desk.port(), moved);
    }
}

#[test]
fn t_shell_09_a_taken_number_is_shown_and_tried_again_with_the_next_project() {
    let desk = Desk::new();
    desk.open(0);
    let number = free_number();
    let other_program = listener(number).unwrap();
    desk.set_port(true, number);
    let status = desk.window.call("agent_status", json!({}));
    let error = status["port"]["error"].as_str().unwrap();
    assert!(error.contains(&number.to_string()) && error.contains("second window"), "{error}");
    assert_eq!((&status["port"]["enabled"], &status["port"]["connection"]), (&json!(true), &Value::Null));
    assert_eq!(status["listening"], true, "the pipe works without the port");

    drop(other_program);
    assert!(desk.port()["connection"].is_null());
    desk.open(1);
    assert_eq!(desk.port()["error"], Value::Null);
    revision(&desk.client());
}

#[test]
fn t_shell_09_settings_that_cannot_be_saved_close_the_port_but_do_not_open_it() {
    let desk = Desk::listening();
    let number = desk.port()["number"].clone();
    let blocked = block(&settings_file(&desk.window.disk));
    let open = desk.port();
    let not_saved = |command: &str, arguments: Value| {
        assert_eq!(desk.window.refusal(command, arguments)["code"], "SAVE_FAILED");
        desk.port()
    };
    assert_eq!(not_saved("agent_set_port_number", json!({ "number": free_number() })), open);
    let closed = json!({ "enabled": false, "number": number, "error": null, "connection": null });
    assert_eq!(not_saved("agent_set_port_enabled", json!({ "enabled": false })), closed);
    assert_eq!(not_saved("agent_set_port_enabled", json!({ "enabled": true })), closed);
    std::fs::remove_dir(blocked).unwrap();
    desk.switch(true);
    desk.client().request("tools/list", json!({}));
}

#[test]
fn t_shell_10_calls_work_on_the_project_that_is_open() {
    let desk = Desk::listening();
    let agent = desk.client();
    let refused = agent.call("project_info", json!({})).unwrap_err();
    assert_eq!(refused["code"], "NO_PROJECT");
    assert!(refused["message"].as_str().unwrap().contains("open"), "{refused}");

    desk.open(0);
    let in_first = agent.call("add_part", json!({ "base_revision": revision(&agent), "name": "Plate" })).unwrap();
    assert_eq!(desk.window.session().snapshot().project.parts.len(), 1);

    desk.open(1);
    let late = json!({ "base_revision": in_first["revision"], "name": "Meant for the first" });
    assert_eq!(agent.call("add_part", late).unwrap_err()["code"], "STALE_REVISION");
    assert!(desk.window.session().snapshot().project.parts.is_empty());
    agent.call("add_part", json!({ "base_revision": revision(&agent), "name": "Cover" })).unwrap();
    assert_eq!(desk.window.session().snapshot().project.parts.len(), 1);

    desk.window.call("project_close", json!({ "discard": true }));
    assert_eq!(agent.call("project_info", json!({})).unwrap_err()["code"], "NO_PROJECT");
}

#[test]
fn t_shell_10_a_call_that_runs_is_cancelled_when_its_project_is_closed() {
    let desk = Desk::listening();
    desk.open(0);
    let agent = desk.client();
    let script = json!({ "base_revision": revision(&agent), "code": ENDLESS });
    let running = thread::spawn({
        let agent = agent.clone();
        move || agent.call("run_script", script)
    });
    wait_until(|| desk.is_busy());
    let begun = Instant::now();
    desk.open(1);
    let error = running.join().unwrap().unwrap_err();
    assert!(begun.elapsed() < SOON, "the script went on: {:?}", begun.elapsed());
    assert_eq!(error["code"], "CANCELLED", "{error}");
    agent.call("project_info", json!({})).unwrap();
}

#[test]
fn t_shell_10_a_program_that_gives_up_ends_its_call() {
    let desk = Desk::listening();
    desk.open(0);
    let agent = desk.client();
    let script = json!({ "name": "run_script", "arguments": { "base_revision": revision(&agent), "code": ENDLESS } });
    let request = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": script });
    let connection = agent.send(&request).unwrap();
    wait_until(|| desk.is_busy());
    drop(connection);
    wait_until(|| !desk.is_busy());
    assert!(desk.window.session().snapshot().project.parts.is_empty());
}

#[test]
fn t_shell_11_the_key_stays_the_same_and_stands_in_a_file_of_its_own() {
    let desk = Desk::listening();
    let authorization = desk.port()["connection"]["authorization"].clone();
    let key = std::fs::read_to_string(key_file(&desk.window.disk)).unwrap();
    assert_eq!(authorization, format!("Bearer {key}"));
    let connection = desk.port()["connection"].take();
    for text in ["claude_code", "codex"].map(|program| connection[program].as_str().unwrap()) {
        assert!(text.contains(&key) && text.contains(connection["url"].as_str().unwrap()), "{text}");
    }
    let claude_code: Value = serde_json::from_str(connection["claude_code"].as_str().unwrap()).unwrap();
    let server = json!({ "type": "http", "url": connection["url"], "headers": { "Authorization": authorization } });
    assert_eq!(claude_code, json!({ "mcpServers": { "allsmith": server } }));

    let settings = std::fs::read_to_string(settings_file(&desk.window.disk)).unwrap();
    let answer = desk.window.call("settings_get", json!({})).to_string();
    assert!(!settings.contains(&key) && !answer.contains(&key));

    desk.set_port(false, 46464);
    assert_eq!(desk.set_port(true, free_number())["connection"]["authorization"], authorization);
    let again = desk.started_again();
    assert_eq!(again.call("agent_status", json!({}))["port"]["connection"]["authorization"], authorization);
}

#[test]
fn t_shell_11_a_new_key_locks_out_whoever_has_the_old_one() {
    let desk = Desk::listening();
    let question = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {} });
    let old = desk.client();
    assert_eq!(old.post(&question).unwrap().0, 200);
    let renewed = desk.window.call("agent_renew_key", json!({}))["port"].take();
    assert_eq!(renewed["number"], desk.port()["number"]);
    assert_eq!(old.post(&question).unwrap().0, 401);
    assert_eq!(client(&renewed).post(&question).unwrap().0, 200);

    desk.window.call("agent_set_enabled", json!({ "enabled": false }));
    desk.window.call("agent_renew_key", json!({}));
    desk.window.call("agent_set_enabled", json!({ "enabled": true }));
    assert_eq!(client(&renewed).post(&question).unwrap().0, 401, "it was replaced while the port was closed");
    assert_eq!(desk.client().post(&question).unwrap().0, 200);
}

#[test]
fn t_shell_11_a_damaged_key_is_replaced() {
    for damaged in ["", "secret", "\u{feff}", &"g".repeat(64)] {
        let desk = Desk::new();
        let file = key_file(&desk.window.disk);
        std::fs::write(&file, damaged).unwrap();
        desk.set_port(true, free_number());
        desk.client().request("tools/list", json!({}));
        assert_ne!(std::fs::read_to_string(file).unwrap(), damaged);
    }
}

#[test]
fn t_shell_11_a_key_that_cannot_be_written_down_does_not_count() {
    let desk = Desk::new();
    let blocked = block(&key_file(&desk.window.disk));
    let number = free_number();
    let status = desk.set_port(true, number);
    assert!(status["error"].as_str().unwrap().contains("key"), "{status}");
    assert!(status["connection"].is_null() && !is_taken(number));

    std::fs::remove_dir(&blocked).unwrap();
    let opened = desk.set_port(true, number);
    std::fs::create_dir(&blocked).unwrap();
    let error = desk.window.refusal("agent_renew_key", json!({}));
    assert_eq!(error["code"], "SAVE_FAILED");
    assert_eq!(desk.port(), opened);
    client(&opened).request("tools/list", json!({}));
}

#[test]
fn t_seam_51_one_agent_on_each_way_and_the_user_work_side_by_side() {
    let desk = Desk::listening();
    desk.open(0);
    let on_port = desk.client();
    let on_pipe = AttachClient::connect(&desk.folders[0]).unwrap();
    let pipe = |tool: &str, arguments: Value| on_pipe.dispatch(tool, arguments).map(|output| json!(output));
    let start = revision(&on_port);
    let part = |base: &Value, name: &str| json!({ "base_revision": base, "name": name });

    let first = on_port.call("add_part", part(&start, "From the port")).unwrap();
    assert_eq!(pipe("add_part", part(&start, "Too late")).unwrap_err().code, "STALE_REVISION");
    pipe("add_part", part(&first["revision"], "From the pipe")).unwrap();
    let rename = json!([{ "type": "rename_part", "part": first["part"], "name": "From the user" }]);
    desk.window.call("change_apply", json!({ "commands": rename, "label": null }));
    let late = on_port.call("add_part", part(&first["revision"], "Too late")).unwrap_err();
    assert_eq!(late["code"], "STALE_REVISION");

    let names = || {
        let snapshot = desk.window.session().snapshot();
        snapshot.project.parts.iter().map(|part| part.name.clone()).collect::<Vec<_>>()
    };
    assert_eq!(names(), ["From the user", "From the pipe"]);
    for expected in [vec!["From the port", "From the pipe"], vec!["From the port"], vec![]] {
        desk.window.call("change_undo", json!({}));
        assert_eq!(names(), expected);
    }
}
