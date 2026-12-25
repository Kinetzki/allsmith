//! Opening, recovering and saving real project folders.

use std::{
    fs,
    path::{Path, PathBuf},
};

use allsmith_project_store::{FolderRepository, ProjectRepository};
use allsmith_session::ErrorCode;
use serde_json::{Value, json};

use crate::support::{Rig, Window, after_a_crash, on_disk};

/// Two folders the user opened before. Only `first` still exists.
fn window() -> (Window, PathBuf, PathBuf) {
    let window = Window::new(
        |disk| {
            fs::create_dir(disk.join("First")).unwrap();
            (on_disk(), vec![disk.join("First"), disk.join("Second")])
        },
        false,
    );
    let (first, second) = (window.disk.path().join("First"), window.disk.path().join("Second"));
    (window, first, second)
}

fn rename(window: &Window, name: &str) -> Result<Value, Value> {
    let commands = json!([{ "type": "rename_project", "name": name }]);
    let answer = window.answer("change_apply", json!({ "commands": commands, "label": null }))?;
    Ok(answer.deserialize().unwrap())
}

fn journal(folder: &Path) -> PathBuf {
    folder.join(".allsmith/journal")
}

fn name(window: &Window) -> String {
    window.session().snapshot().project.name.clone()
}

#[test]
fn a_recent_folder_that_is_gone_is_reported_and_not_created() {
    let (window, first, second) = window();
    window.open(&first);
    let error = window.refusal("project_open_recent", json!({ "folder": second, "discard": false }));
    assert_eq!(
        error,
        json!({ "code": "NOT_FOUND", "message": "the project folder no longer exists", "details": null })
    );
    assert!(!second.exists());
    assert_eq!(window.call("project_current", json!({}))["folder"], json!(first));
    let settings = window.call("settings_get", json!({}));
    assert_eq!(settings["recent"], json!([first, second]));
    let settings = window.call("settings_forget_project", json!({ "folder": second }));
    assert_eq!(settings["recent"], json!([first]));
}

#[test]
fn only_a_new_project_creates_a_folder_and_never_over_something_else() {
    let (window, first, second) = window();
    let desktop = window.desktop();
    assert_eq!(desktop.create_project(&second, false).unwrap().folder, second.display().to_string());
    assert!(second.is_dir());
    assert_eq!(window.call("settings_get", json!({}))["recent"], json!([second, first]));

    fs::write(first.join("notes.txt"), "mine").unwrap();
    assert_eq!(desktop.create_project(&first, false).unwrap_err().code, ErrorCode::FileExists);
    assert_eq!(fs::read_dir(&first).unwrap().count(), 1);
    let deep = window.disk.path().join("missing/deep");
    assert_eq!(desktop.create_project(&deep, false).unwrap_err().code, ErrorCode::NotFound);
    assert!(!window.disk.path().join("missing").exists());

    rename(&window, "Unsaved").unwrap();
    let third = window.disk.path().join("Third");
    assert_eq!(desktop.create_project(&third, false).unwrap_err().code, ErrorCode::InvalidArgs);
    assert!(!third.exists(), "unsaved work is asked about before anything is created");
}

#[test]
fn a_folder_that_another_program_has_open_is_refused_and_the_current_project_stays() {
    let (window, first, second) = window();
    fs::create_dir(&second).unwrap();
    window.open(&first);
    let elsewhere = FolderRepository::open(&second).unwrap();
    let error = window.refusal("project_open_recent", json!({ "folder": second, "discard": false }));
    assert_eq!(error["code"], "PROJECT_LOCKED");
    assert_eq!(window.call("project_current", json!({}))["folder"], json!(first));
    drop(elsewhere);
    window.open(&second);
    FolderRepository::open(&first).unwrap();
}

#[test]
fn unsaved_work_is_neither_replaced_nor_closed_without_an_answer() {
    let (window, first, second) = window();
    fs::create_dir(&second).unwrap();
    window.open(&first);
    rename(&window, "Unsaved").unwrap();
    let elsewhere = json!({ "folder": second, "discard": false });
    let refusals = [
        ("project_open_recent", elsewhere),
        ("project_close", json!({ "discard": false })),
        ("window_close", json!({ "discard": false })),
    ];
    for (command, arguments) in refusals {
        assert_eq!(window.refusal(command, arguments)["message"], "the open project has unsaved changes", "{command}");
        assert_eq!(name(&window), "Unsaved");
    }
    window.call("project_open_recent", json!({ "folder": second, "discard": true }));
    assert_eq!(window.open(&first)["recovery"], "none", "discarded work does not come back");
}

#[test]
#[ignore = "slow"]
fn a_project_whose_unsaved_work_cannot_be_discarded_stays_open() {
    let rig = Rig::with_access(true);
    rig.window.call("change_apply", rig.rename("Unsaved"));
    rig.repository.block_journal(true);
    let again = json!({ "folder": rig.folder, "discard": true });
    let discarding =
        [("project_close", json!({ "discard": true })), ("project_open_recent", again), ("project_reload", json!({}))];
    for (command, arguments) in discarding {
        assert_eq!(rig.window.refusal(command, arguments)["code"], "SAVE_FAILED", "{command}");
        assert_eq!(rig.window.call("project_current", json!({}))["folder"], json!(rig.folder));
        assert_eq!(rig.window.call("agent_status", json!({}))["listening"], true, "{command}");
    }
    rig.repository.block_journal(false);
    rig.window.call("change_apply", rig.rename("Still at work"));
    rig.window.call("project_close", json!({ "discard": true }));
    assert!(rig.repository.journal().is_empty());
}

#[test]
fn t_shell_05_the_window_learns_when_a_power_loss_can_damage_the_project() {
    let rig = Rig::new();
    let is_drive_fragile = || rig.window.call("project_current", json!({}))["is_drive_fragile"].clone();
    assert_eq!(is_drive_fragile(), false);
    rig.repository.put_on_fragile_drive();
    assert_eq!(is_drive_fragile(), true);
}

#[test]
fn a_folder_that_is_opened_twice_is_read_again_and_never_locks_itself_out() {
    let (window, first, _) = window();
    let desktop = window.desktop();
    std::thread::scope(|scope| {
        let attempts = [(); 4].map(|()| scope.spawn(|| desktop.open_project(&first, false)));
        for attempt in attempts {
            assert_eq!(attempt.join().unwrap().unwrap().folder, first.display().to_string());
        }
    });
    rename(&window, "Unsaved").unwrap();
    let otherwise_written = first.join("..").join("FIRST");
    assert_eq!(desktop.open_project(&otherwise_written, false).unwrap_err().code, ErrorCode::InvalidArgs);
    desktop.open_project(&otherwise_written, true).unwrap();
    assert_eq!(name(&window), "First");
    window.call("project_close", json!({ "discard": false }));
    FolderRepository::open(&first).unwrap();
}

#[test]
fn work_that_a_crash_left_behind_waits_for_the_users_answer() {
    for (answer, expected) in [("restore", "Unsaved"), ("discard", "Saved")] {
        let (window, first, _) = window();
        window.open(&first);
        rename(&window, "Saved").unwrap();
        window.call("project_save", json!({}));
        rename(&window, "Unsaved").unwrap();

        let folder = after_a_crash(&first);
        let window = Window::new(|_| (on_disk(), vec![folder.path().to_owned()]), false);
        assert_eq!(window.open(folder.path())["recovery"], "available");
        assert_eq!(rename(&window, "Hasty").unwrap_err()["code"], "RECOVERY_PENDING");
        assert_eq!(window.refusal("project_save", json!({}))["code"], "RECOVERY_PENDING");
        window.call("project_recover", json!({ "answer": answer }));
        assert_eq!(name(&window), expected);
        assert_eq!(window.call("project_current", json!({}))["recovery"], "none");
        assert_eq!(window.session().snapshot().dirty, answer == "restore");
    }
}

#[test]
fn t_shell_04_unsaved_work_goes_over_changed_files_only_when_the_user_says_so() {
    let (window, first, _) = window();
    window.open(&first);
    rename(&window, "Saved").unwrap();
    window.call("project_save", json!({}));
    rename(&window, "Mine").unwrap();
    let folder = after_a_crash(&first);
    let file = folder.path().join("project.json");
    let theirs = fs::read_to_string(&file).unwrap().replace("Saved", "Edited elsewhere");
    fs::write(&file, &theirs).unwrap();

    let window = Window::new(|_| (on_disk(), vec![folder.path().to_owned()]), false);
    assert_eq!(window.open(folder.path())["recovery"], "available");
    let refused = window.refusal("project_recover", json!({ "answer": "restore" }));
    assert_eq!(refused["code"], "EXTERNAL_CHANGE_CONFLICT");
    assert_eq!(refused["details"]["files"], json!(["project.json"]));
    assert_eq!(name(&window), "Edited elsewhere");

    window.call("project_recover", json!({ "answer": "restore_over_changes" }));
    assert_eq!(name(&window), "Mine");
    assert_eq!(fs::read_to_string(&file).unwrap(), theirs, "nothing is written before the user saves");
    window.call("project_save", json!({}));
    assert!(fs::read_to_string(&file).unwrap().contains("Mine"));
}

#[test]
fn a_damaged_recovery_record_is_kept_until_the_user_discards_it() {
    let (window, first, _) = window();
    window.open(&first);
    // Only damage before an intact entry counts. A broken last one is an interrupted write.
    rename(&window, "Unsaved").unwrap();
    rename(&window, "Unsaved too").unwrap();
    let folder = after_a_crash(&first);
    let first = folder.path();
    let mut damaged = fs::read(journal(first)).unwrap();
    damaged[..8].fill(0xff);
    fs::write(journal(first), &damaged).unwrap();

    let window = Window::new(|_| (on_disk(), vec![first.to_owned()]), false);
    assert_eq!(window.open(first)["recovery"], "damaged");
    for answer in ["restore", "restore_over_changes"] {
        assert_eq!(window.refusal("project_recover", json!({ "answer": answer }))["code"], "CORRUPT_FILE");
    }
    assert_eq!(rename(&window, "New work").unwrap()["warnings"], json!(["RECOVERY_UNAVAILABLE"]));
    assert_eq!(window.refusal("project_save", json!({}))["code"], "RECOVERY_PENDING");
    window.call("project_close", json!({ "discard": true }));
    assert_eq!(fs::read(journal(first)).unwrap(), damaged, "closing does not clear it");

    assert_eq!(window.open(first)["recovery"], "damaged");
    window.call("project_recover", json!({ "answer": "discard" }));
    assert_eq!(window.call("project_current", json!({}))["recovery"], "none");
    assert_eq!(rename(&window, "New work").unwrap()["warnings"], json!([]));
    window.call("project_save", json!({}));
}

#[test]
fn a_save_over_another_programs_changes_is_refused_until_the_project_is_reloaded() {
    let (window, first, _) = window();
    window.open(&first);
    rename(&window, "Saved").unwrap();
    window.call("project_save", json!({}));
    let file = first.join("project.json");
    let edited = fs::read_to_string(&file).unwrap().replace("Saved", "Edited elsewhere");
    fs::write(&file, &edited).unwrap();
    rename(&window, "Mine").unwrap();
    let error = window.refusal("project_save", json!({}));
    assert_eq!(error["code"], "EXTERNAL_CHANGE_CONFLICT");
    assert_eq!(error["details"]["files"], json!(["project.json"]));
    assert_eq!(fs::read_to_string(&file).unwrap(), edited);
    assert_eq!(window.call("project_reload", json!({}))["recovery"], "none");
    assert_eq!(name(&window), "Edited elsewhere");
}

#[test]
fn unsaved_work_is_not_given_up_for_files_that_cannot_be_read() {
    let (window, first, _) = window();
    window.open(&first);
    rename(&window, "Saved").unwrap();
    window.call("project_save", json!({}));
    rename(&window, "Mine").unwrap();
    let file = first.join("project.json");
    let intact = fs::read(&file).unwrap();
    fs::write(&file, "{").unwrap();
    assert_eq!(window.refusal("project_reload", json!({}))["code"], "CORRUPT_FILE");
    assert_eq!(name(&window), "Mine");
    fs::write(&file, intact).unwrap();
    let after_a_crash = after_a_crash(&first);
    let repository = FolderRepository::open(after_a_crash.path()).unwrap();
    repository.load().unwrap();
    assert_eq!(repository.read_journal().unwrap().len(), 1, "the refused reload left the journal alone");
    window.call("project_reload", json!({}));
    assert_eq!(name(&window), "Saved");
}
