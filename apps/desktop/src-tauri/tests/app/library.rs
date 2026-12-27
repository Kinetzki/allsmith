//! The library on its way to the window.

use std::{fs, sync::Arc};

use allsmith_desktop_lib::{settings::FolderKind, state::Desktop};
use allsmith_electronics_model::testing::Sample;
use allsmith_flat_scene::SceneUpdate;
use allsmith_session::testing::samples::electronics;
use serde_json::{Value, json};
use tauri::{Manager, ipc::InvokeResponseBody};

use crate::support::{Rig, Window, on_disk, settings_file};

fn picture(rig: &Rig, kind: &str, name: &str, turn: u16) -> SceneUpdate {
    let look = json!({ "kind": kind, "name": name, "unit": 1, "turn": turn, "mirrored": false });
    let InvokeResponseBody::Raw(bytes) = rig.window.answer("library_scene", look).unwrap() else {
        panic!("scenes must not travel as JSON")
    };
    SceneUpdate::decode(&bytes).unwrap()
}

#[test]
fn t_seam_46_what_the_user_searches_arrives_with_its_picture() {
    let rig = Rig::new();
    let found = rig.window.call("library_search", json!({ "query": { "kind": "symbol", "text": "mcu" } }));
    assert_eq!((&found["total"], &found["entries"][0]["name"]), (&json!(1), &json!("Device:MCU")));
    let item = rig.window.call("library_item", json!({ "kind": "symbol", "name": "Device:MCU" }));
    assert_eq!((&item["type"], &item["symbol"]["units"][0]["pins"][2]["name"]), (&json!("symbol"), &json!("SDA")));
    let upright = picture(&rig, "symbol", "Device:MCU", 0);
    assert!(!upright.pieces.is_empty());
    assert_ne!(picture(&rig, "symbol", "Device:MCU", 90).pieces, upright.pieces);

    let item = rig.window.call("library_item", json!({ "kind": "footprint", "name": "Samples:R_0603" }));
    assert_eq!((&item["type"], &item["footprint"]["pads"][1]["number"]), (&json!("footprint"), &json!("2")));
    assert!(!picture(&rig, "footprint", "Samples:R_0603", 0).pieces.is_empty());
}

#[test]
fn a_part_of_the_project_is_shown_as_it_was_corrected() {
    let rig = Rig::new();
    let mut symbol =
        rig.window.call("library_item", json!({ "kind": "symbol", "name": "Device:MCU" }))["symbol"].take();
    let id = symbol["id"].clone();
    symbol["units"][0]["pins"][0]["name"] = json!("A longer name");
    let commands = json!([{ "type": "add_symbol", "symbol": symbol }]);
    rig.window.call("change_apply", json!({ "commands": commands, "label": null }));
    let look = json!({ "part": { "type": "symbol", "symbol": id }, "unit": 1 });
    let InvokeResponseBody::Raw(bytes) = rig.window.answer("library_part_scene", look).unwrap() else {
        panic!("scenes must not travel as JSON")
    };
    let of_project = SceneUpdate::decode(&bytes).unwrap();
    assert_ne!(of_project.pieces, picture(&rig, "symbol", "Device:MCU", 0).pieces);

    let gone = json!({ "part": { "type": "footprint", "footprint": id }, "unit": 1 });
    assert_eq!(rig.window.refusal("library_part_scene", gone)["code"], "NOT_FOUND");
}

#[test]
fn t_session_43_the_window_adds_a_component_to_the_own_library_and_hears_what_went_along() {
    let rig = Rig::new();
    let sample = Sample::new().with("MCU", &["U1"]);
    let commands = electronics(&sample, sample.board());
    rig.window.call("change_apply", json!({ "commands": commands, "label": null }));
    let part = json!({ "type": "component", "circuit": sample.circuit.id, "component": sample.id_of("U1") });
    let add = json!({ "part": part, "replace": false });
    let added = json!({
        "names": ["Own:MCU"], "simulation_model": null, "models_differ": false, "model_of_old_value": false,
    });
    assert_eq!(rig.window.call("library_add", add.clone()), added);
    assert_eq!(rig.window.refusal("library_add", add)["details"]["id"], "Own:MCU");
}

#[test]
fn a_part_that_the_library_lacks_is_refused_by_name() {
    let rig = Rig::new();
    let look = |name: &str| json!({ "kind": "symbol", "name": name, "unit": 1, "turn": 0, "mirrored": false });
    for command in ["library_item", "library_scene"] {
        let mut arguments = look("Device:Nothing");
        if command == "library_item" {
            arguments = json!({ "kind": "symbol", "name": "Device:Nothing" });
        }
        let refused = rig.window.refusal(command, arguments);
        assert_eq!(refused["code"], "NOT_FOUND", "{command}: {refused}");
        assert!(refused["message"].as_str().unwrap().contains("Device:Nothing"), "{refused}");
    }
    rig.window.answer("library_scene", look("../../secret")).unwrap_err();
}

#[test]
fn without_a_project_there_is_nothing_to_search_for() {
    let window = Window::new(|_| (on_disk(), Vec::new()), false);
    let refused = window.refusal("library_search", json!({ "query": { "kind": "symbol", "text": "" } }));
    assert_ne!(refused["code"], Value::Null);
}

#[test]
fn the_folder_of_the_own_library_can_be_another_one_from_now_on() {
    let window = Window::new(|_| (on_disk(), Vec::new()), false);
    let written = || serde_json::from_slice::<Value>(&fs::read(settings_file(&window.disk)).unwrap()).unwrap();
    let chosen = window.disk.path().join("Parts");
    let desktop = Arc::clone(&window.app.state::<Arc<Desktop>>());
    desktop.use_folder(FolderKind::Library, Some(chosen.clone())).unwrap();
    assert_eq!(window.call("settings_get", json!({}))["folders"]["library"], json!(chosen));
    assert_eq!(window.call("library_own", json!({}))["folder"], json!(chosen));
    assert_eq!(
        written()["folders"],
        json!({ "library": chosen, "shapes": null }),
        "a server without a window reads it"
    );

    let settings = window.call("settings_usual_folder", json!({ "kind": "library" }));
    assert_eq!(settings["folders"]["library"], Value::Null);
    assert_eq!(window.call("library_own", json!({}))["folder"], Value::Null);
    assert_eq!(written()["folders"]["library"], Value::Null);
}
