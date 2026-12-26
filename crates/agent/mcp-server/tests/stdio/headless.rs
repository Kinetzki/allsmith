use std::time::{Duration, Instant};

use allsmith_project_store::{FolderRepository, ProjectRepository, StoreError};
use serde_json::json;

use crate::{start, start_and_cancel_script, start_script};

const ENDLESS: &str = "design.add_part({ name: 'Half done' }); while (true) {}";

#[test]
fn t_mcp_02_t_seam_20_without_the_app_the_server_works_on_the_folder() {
    let folder = tempfile::tempdir().unwrap();
    let mut client = start(folder.path());
    let info = client.call("project_info", json!({})).unwrap();
    let name = folder.path().file_name().unwrap().to_str().unwrap();
    assert_eq!((&info["name"], &info["parts"]), (&json!(name), &json!(0)));
    assert!(matches!(FolderRepository::open(folder.path()), Err(StoreError::Locked)));

    let added = client.call("add_part", json!({ "base_revision": info["revision"], "name": "Bracket" })).unwrap();
    assert_eq!(added["revision"], info["revision"].as_u64().unwrap() + 1);
    let stale = client.call("add_part", json!({ "base_revision": info["revision"], "name": "Late" }));
    assert_eq!(stale.unwrap_err()["code"], "STALE_REVISION");
    assert_eq!(client.call("project_info", json!({})).unwrap()["unsaved_changes"], false);
    let log = client.finish();
    assert!(log.contains("add_part") && !log.contains("Bracket"), "{log}");

    let files = FolderRepository::open(folder.path()).unwrap().load().unwrap().unwrap();
    assert!(files.values().any(|text| text.contains("Bracket")), "every change is saved: {files:?}");
}

#[test]
fn t_mcp_11_without_the_app_the_server_shows_its_own_log_and_state() {
    let folder = tempfile::tempdir().unwrap();
    let mut client = start(folder.path());
    let base = client.call("project_info", json!({})).unwrap()["revision"].clone();
    client.call("add_part", json!({ "base_revision": base, "name": "Bracket" })).unwrap();
    let info = client.call("app_info", json!({})).unwrap();
    assert_eq!((&info["runs_in"], &info["unsaved_changes"]), (&json!("server"), &json!(false)));
    assert_eq!(info["folder"], folder.path().to_str().unwrap());
    let log = client.call("get_log", json!({})).unwrap();
    let entries: Vec<_> = log["entries"].as_array().unwrap().iter().map(|entry| entry.as_str().unwrap()).collect();
    assert!(entries.last().unwrap().contains("app_info"), "{entries:#?}");
    assert!(entries.iter().any(|entry| entry.contains("add_part")) && !log.to_string().contains("Bracket"));
    let earlier = client.call("get_log", json!({ "previous_run": true })).unwrap_err();
    assert_eq!(earlier["code"], "NOT_FOUND");
    client.finish();
}

#[test]
fn t_script_09_a_cancelled_script_ends_and_leaves_nothing_behind() {
    let folder = tempfile::tempdir().unwrap();
    let mut client = start(folder.path());
    let base = client.call("project_info", json!({})).unwrap()["revision"].clone();
    let begun = Instant::now();
    start_and_cancel_script(&mut client, json!({ "base_revision": base, "code": ENDLESS }));
    client.call("add_part", json!({ "base_revision": base, "name": "Bracket" })).unwrap();
    assert!(begun.elapsed() < Duration::from_secs(10), "the script went on: {:?}", begun.elapsed());
    let model = client.call("get_model", json!({})).unwrap();
    assert_eq!(model["parts"].as_array().unwrap().len(), 1);
    client.finish();
}

/// Takes five seconds, because the protocol library lets running calls finish for that long.
#[test]
#[ignore = "slow"]
fn t_script_09_a_script_is_given_up_when_its_client_has_left() {
    let folder = tempfile::tempdir().unwrap();
    let mut client = start(folder.path());
    let base = client.call("project_info", json!({})).unwrap()["revision"].clone();
    start_script(&mut client, json!({ "base_revision": base, "code": ENDLESS }));
    let log = client.finish();
    assert!(log.contains("CANCELLED"), "the script was never told: {log}");
    let saved = FolderRepository::open(folder.path()).unwrap().load().unwrap().unwrap_or_default();
    assert!(!saved.values().any(|text| text.contains("Half done")), "{saved:?}");
}

#[test]
fn after_an_outside_change_the_files_are_read_again() {
    let folder = tempfile::tempdir().unwrap();
    let mut client = start(folder.path());
    let base = client.call("project_info", json!({})).unwrap()["revision"].clone();
    let added = client.call("add_part", json!({ "base_revision": base, "name": "Bracket" })).unwrap();
    let file = folder.path().join("parts").join(format!("{}.json", added["part"].as_str().unwrap()));
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, text.replace("Bracket", "Bracket from git")).unwrap();

    let late = json!({ "base_revision": added["revision"], "name": "Second" });
    let refused = client.call("add_part", late.clone()).unwrap_err();
    assert_eq!(refused["code"], "EXTERNAL_CHANGE_CONFLICT");
    assert!(refused["message"].as_str().unwrap().contains("get_model"), "{refused}");

    assert_eq!(client.call("add_part", late).unwrap_err()["code"], "STALE_REVISION");
    let model = client.call("get_model", json!({})).unwrap();
    assert_eq!(model["parts"][0]["name"], "Bracket from git");
    client.call("add_part", json!({ "base_revision": model["revision"], "name": "Second" })).unwrap();
    client.finish();
}

#[test]
fn a_damaged_project_is_reported_and_left_alone() {
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(folder.path().join("project.json"), "{ damaged").unwrap();
    let mut client = start(folder.path());
    let refused = client.call("get_model", json!({})).unwrap_err();
    assert_eq!(refused["code"], "CORRUPT_FILE", "{refused}");
    client.finish();
    assert_eq!(std::fs::read_to_string(folder.path().join("project.json")).unwrap(), "{ damaged");
}
