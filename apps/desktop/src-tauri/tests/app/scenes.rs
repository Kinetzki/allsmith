use std::collections::HashMap;

use allsmith_doc_model::{AssemblyId, Command, Instance, InstanceId, Transform};
use allsmith_mesh_data::{SceneBody, decode_scene};
use serde_json::{Value, json};
use tauri::ipc::InvokeResponseBody;

use crate::support::Rig;

fn fetch(rig: &Rig, model: &Value, known: &HashMap<String, String>) -> (Value, Vec<SceneBody>) {
    let answer = rig.window.answer("scene_changes", json!({ "model": model, "known": known })).unwrap();
    let InvokeResponseBody::Raw(bytes) = answer else { panic!("meshes must not travel as JSON") };
    let (length, rest) = bytes.split_first_chunk().unwrap();
    let (header, scene) = rest.split_at(u32::from_le_bytes(*length) as usize);
    (serde_json::from_slice(header).unwrap(), decode_scene(scene).unwrap())
}

fn hashes(header: &Value) -> HashMap<String, String> {
    let text = |value: &Value| value.as_str().unwrap().to_owned();
    header["bodies"].as_array().unwrap().iter().map(|body| (text(&body["id"]), text(&body["hash"]))).collect()
}

#[test]
fn t_seam_23_meshes_arrive_as_the_bytes_the_session_holds() {
    let rig = Rig::new();
    let model = json!({ "type": "part", "id": rig.sample.part });
    let (header, bodies) = fetch(&rig, &model, &HashMap::new());
    let session = rig.window.session();
    assert_eq!(bodies, session.part_scene(rig.sample.part).unwrap());
    assert_eq!(bodies.len(), 1);
    assert_eq!(header["revision"], session.snapshot().revision);
    assert_eq!(header["bodies"][0]["id"], bodies[0].id);
}

#[test]
fn t_seam_23_only_what_the_window_does_not_have_yet_is_sent() {
    let rig = Rig::new();
    let assembly = AssemblyId::new();
    let place = |x: f64| Instance {
        id: InstanceId::new(),
        name: format!("at {x}"),
        part: rig.sample.part,
        placement: Transform { translation: [x, 0.0, 0.0], ..Transform::IDENTITY },
        grounded: false,
    };
    let (still, moving) = (place(0.0), place(50.0));
    let (still_id, moving_id) = (still.id, moving.id);
    let commands = vec![
        Command::AddAssembly { id: assembly, name: "Pair".to_owned() },
        Command::AddInstance { assembly, instance: still },
        Command::AddInstance { assembly, instance: moving },
    ];
    rig.window.call("change_apply", json!({ "commands": commands, "label": null }));
    let model = json!({ "type": "assembly", "id": assembly });
    let (first, bodies) = fetch(&rig, &model, &HashMap::new());
    assert_eq!(bodies.len(), 2);

    let known = hashes(&first);
    let (same, nothing) = fetch(&rig, &model, &known);
    assert_eq!((same["bodies"].clone(), nothing.len()), (first["bodies"].clone(), 0));

    let placement = Transform { translation: [80.0, 0.0, 0.0], ..Transform::IDENTITY };
    let shift = Command::PlaceInstance { assembly, instance: moving_id, placement, grounded: false };
    rig.window.call("change_apply", json!({ "commands": [shift], "label": null }));
    let (_, changed) = fetch(&rig, &model, &known);
    let ids: Vec<_> = changed.iter().map(|body| body.id.clone()).collect();
    assert_eq!(ids.len(), 1);
    assert!(ids[0].starts_with(&moving_id.to_string()), "{ids:?}");

    let remove = Command::DeleteInstance { assembly, instance: still_id };
    rig.window.call("change_apply", json!({ "commands": [remove], "label": null }));
    let (left, _) = fetch(&rig, &model, &known);
    assert_eq!(hashes(&left).into_keys().collect::<Vec<_>>(), ids);
}
