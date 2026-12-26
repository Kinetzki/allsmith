use std::path::Path;

use allsmith_agent_tools::{ToolDispatcher, ToolOutput};
use allsmith_attach_channel::{AttachClient, AttachError};
use allsmith_desktop_lib::{
    agent_access::setup_command,
    settings::{SettingsFile, Theme},
};
use allsmith_doc_model::Command;
use allsmith_session::{Actor, ChangeRequest, ErrorCode};
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::support::{Rig, refused, settings_file};

fn switch(rig: &Rig, enabled: bool) -> Value {
    rig.window.call("agent_set_enabled", json!({ "enabled": enabled }))
}

fn is_reachable(rig: &Rig) -> bool {
    match AttachClient::connect(Path::new(&rig.folder)) {
        Ok(_) => true,
        Err(AttachError::NotListening) => false,
        Err(other) => panic!("the channel neither listens nor is closed: {other}"),
    }
}

#[test]
fn t_shell_03_agents_are_kept_out_on_the_first_run_and_after_unreadable_settings() {
    let disk = TempDir::new().unwrap();
    let file = settings_file(&disk);
    assert!(!SettingsFile::load(file.clone()).get().agent_access);
    for damaged in ["", "{", "{\"agent_access\": \"true\"}", "[true]", "{\"theme\": \"dark\"}"] {
        std::fs::write(&file, damaged).unwrap();
        assert!(!SettingsFile::load(file.clone()).get().agent_access, "{damaged:?}");
    }
}

#[test]
fn t_shell_03_the_switch_opens_and_closes_the_channel_and_is_remembered() {
    let rig = Rig::new();
    let status = rig.window.call("agent_status", json!({}));
    assert_eq!((&status["enabled"], &status["listening"]), (&json!(false), &json!(false)));
    for enabled in [true, true, false, false, true] {
        let status = switch(&rig, enabled);
        assert_eq!((&status["enabled"], &status["listening"]), (&json!(enabled), &json!(enabled)));
        assert_eq!(status["error"], Value::Null);
        assert_eq!(is_reachable(&rig), enabled);
        let saved = SettingsFile::load(settings_file(&rig.window.disk)).get();
        assert_eq!(saved.agent_access, enabled);
    }
}

#[test]
fn t_shell_03_an_agent_that_is_still_connected_changes_nothing_once_the_switch_is_off() {
    let rig = Rig::with_access(true);
    let session = rig.window.session();
    let rename = |name: &str| {
        let commands = vec![Command::RenamePart { part: rig.sample.part, name: name.to_owned() }];
        let base_revision = Some(session.snapshot().revision);
        session.apply(ChangeRequest { actor: Actor::Agent, base_revision, commands, label: None })
    };
    rename("Allowed").unwrap();
    switch(&rig, false);
    assert_eq!(rename("Too late").unwrap_err().code, ErrorCode::Cancelled);
    switch(&rig, true);
    rename("Allowed again").unwrap();
}

#[test]
#[ignore = "slow"]
fn t_shell_03_the_channel_exists_only_while_a_project_is_open() {
    let rig = Rig::closed(true);
    let status = rig.window.call("agent_status", json!({}));
    let port = json!({ "enabled": false, "number": 46464, "error": null, "connection": null });
    let closed = json!({ "enabled": true, "listening": false, "error": null, "setup_command": null, "port": port });
    assert_eq!(status, closed);
    assert!(!is_reachable(&rig));
    rig.window.open(Path::new(&rig.folder));
    assert!(is_reachable(&rig));
    rig.window.call("project_close", json!({ "discard": false }));
    assert!(!is_reachable(&rig));
}

#[test]
fn t_shell_03_agents_are_locked_out_even_when_the_setting_cannot_be_saved() {
    let rig = Rig::with_access(true);
    assert!(is_reachable(&rig));
    // Settings are written beside the old file first, which a folder of that name prevents.
    std::fs::create_dir(settings_file(&rig.window.disk).with_extension("json.new")).unwrap();
    let error = rig.window.refusal("agent_set_enabled", json!({ "enabled": false }));
    assert_eq!(error["code"], "SAVE_FAILED");
    assert!(!is_reachable(&rig));
    rig.window.call("project_reload", json!({}));
    assert!(!is_reachable(&rig), "opening a project does not let them in again");
    let error = rig.window.refusal("agent_set_enabled", json!({ "enabled": true }));
    assert_eq!(error["code"], "SAVE_FAILED");
    assert!(!is_reachable(&rig), "what cannot be saved is not switched on");
}

#[test]
fn t_shell_03_another_window_does_not_switch_agents_on_again() {
    let disk = TempDir::new().unwrap();
    let file = settings_file(&disk);
    let first = SettingsFile::load(file.clone());
    first.update(|settings| settings.agent_access = true).unwrap();
    let second = SettingsFile::load(file.clone());
    first.withdraw_agent_access().unwrap();
    second.update(|settings| settings.theme = Theme::Dark).unwrap();
    second.remember_project(Path::new(r"C:\Bracket")).unwrap();
    assert!(second.get().agent_access, "the switch of the other window is not its own");
    let next_start = SettingsFile::load(file).get();
    assert!(!next_start.agent_access);
    assert_eq!(next_start.theme, Theme::Dark);
}

#[test]
fn two_windows_keep_each_others_recent_projects() {
    let disk = TempDir::new().unwrap();
    let file = settings_file(&disk);
    let [first, second] = [(); 2].map(|()| SettingsFile::load(file.clone()));
    first.remember_project(Path::new("A")).unwrap();
    second.remember_project(Path::new("B")).unwrap();
    first.forget_project("A").unwrap();
    first.remember_project(Path::new("C")).unwrap();
    assert_eq!(SettingsFile::load(file).get().recent, ["C", "B"]);
}

#[test]
fn t_shell_03_the_setup_command_holds_nothing_a_terminal_would_run() {
    let server = Path::new(r"C:\Program Files\allsmith\cad-mcp.exe");
    let command = setup_command(server, Path::new(r"D:\Work & Co\Bracket (2)"));
    let expected =
        r#"claude mcp add allsmith -- "C:\Program Files\allsmith\cad-mcp.exe" --project "D:\Work & Co\Bracket (2)""#;
    assert_eq!(command.as_deref(), Some(expected));
    for folder in [r"D:\$(calc)", r"D:\a`b", r"D:\%PATH%", "D:\\a\u{201d}; calc; \u{201c}b", "D:\\a\u{201e}b", r"D:\"] {
        assert_eq!(setup_command(server, Path::new(folder)), None, "{folder}");
    }
}

#[test]
fn t_seam_22_agents_work_through_the_real_channel_until_it_is_switched_off() {
    let rig = Rig::with_access(true);
    let agent = AttachClient::connect(Path::new(&rig.folder)).unwrap();
    let ToolOutput::Json { value } = agent.dispatch("project_info", json!({})).unwrap() else { panic!("no JSON") };
    let revision = value["revision"].as_u64().unwrap();
    assert_eq!(revision, rig.window.session().snapshot().revision);

    let heard = rig.window.heard("session");
    let rename = json!({ "base_revision": revision, "item": { "type": "part", "id": rig.sample.part }, "name": "Lid" });
    agent.dispatch("rename_item", rename).unwrap();
    let event = heard.lock().unwrap()[0].clone();
    assert_eq!((&event["actor"], &event["revision"]), (&json!("agent"), &json!(revision + 1)));
    let after = rig.snapshot();
    assert_eq!(after["project"]["parts"][0]["name"], "Lid");
    assert_eq!(after["undo"]["actor"], "agent");
    assert_eq!(after["dirty"], true, "only the user saves");

    switch(&rig, false);
    assert!(!is_reachable(&rig));
    let error = refused("a tool call", agent.dispatch("project_info", json!({})).map_err(|error| json!(error)));
    assert_eq!(error["code"], "APP_DISCONNECTED");
}
