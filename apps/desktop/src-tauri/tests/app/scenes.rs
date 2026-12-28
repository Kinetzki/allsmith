use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

use allsmith_doc_model::{AssemblyId, BoardId, Command, Instance, InstanceId, Member, Transform};
use allsmith_electronics_model::{Board, BoardEdit, BoardOutline, Point, Shape};
use allsmith_mesh_data::{SceneBody, SceneShape, ShapeKey, decode_scene};
use serde_json::{Value, json};
use tauri::ipc::InvokeResponseBody;

use crate::support::Rig;

/// `held` are the bodies that the window has, one of which can have a shape that is not sent again.
fn fetch(rig: &Rig, model: &Value, known: &HashMap<String, String>, held: &[SceneBody]) -> (Value, Vec<SceneBody>) {
    ask(rig, json!({ "model": model, "known": known, "exploded": false }), held)
}

fn ask(rig: &Rig, question: Value, held: &[SceneBody]) -> (Value, Vec<SceneBody>) {
    let answer = rig.window.answer("scene_changes", question).unwrap();
    let InvokeResponseBody::Raw(bytes) = answer else { panic!("meshes must not travel as JSON") };
    let (length, rest) = bytes.split_first_chunk().unwrap();
    let (header, scene) = rest.split_at(u32::from_le_bytes(*length) as usize);
    let shape = |key: ShapeKey| -> Option<Arc<SceneShape>> {
        held.iter().find(|body| body.shape.key() == key).map(|body| Arc::clone(&body.shape))
    };
    (serde_json::from_slice(header).unwrap(), decode_scene(scene, shape).unwrap())
}

fn instance(rig: &Rig, translation: [f64; 3]) -> Instance {
    Instance {
        id: InstanceId::new(),
        name: String::new(),
        member: Member::Part(rig.sample.part),
        placement: Transform { translation, ..Transform::IDENTITY },
        grounded: false,
    }
}

fn hashes(header: &Value) -> HashMap<String, String> {
    let text = |value: &Value| value.as_str().unwrap().to_owned();
    header["bodies"].as_array().unwrap().iter().map(|body| (text(&body["id"]), text(&body["hash"]))).collect()
}

#[test]
fn t_seam_23_meshes_arrive_as_the_bytes_the_session_holds() {
    let rig = Rig::new();
    let model = json!({ "type": "part", "id": rig.sample.part });
    let (header, bodies) = fetch(&rig, &model, &HashMap::new(), &[]);
    let session = rig.window.session();
    assert_eq!(bodies, session.view().part_scene(rig.sample.part).unwrap());
    assert_eq!(bodies.len(), 1);
    assert_eq!(header["revision"], session.snapshot().revision);
    assert_eq!(header["bodies"][0]["id"], bodies[0].id);
}

#[test]
fn t_seam_23_only_what_the_window_does_not_have_yet_is_sent() {
    let rig = Rig::new();
    let assembly = AssemblyId::new();
    let (still, moving) = (instance(&rig, [0.0; 3]), instance(&rig, [50.0, 0.0, 0.0]));
    let (still_id, moving_id) = (still.id, moving.id);
    let commands = vec![
        Command::AddAssembly { id: assembly, name: "Pair".to_owned() },
        Command::AddInstance { assembly, instance: still },
        Command::AddInstance { assembly, instance: moving },
    ];
    rig.window.call("change_apply", json!({ "commands": commands, "label": null }));
    let model = json!({ "type": "assembly", "id": assembly });
    let (first, bodies) = fetch(&rig, &model, &HashMap::new(), &[]);
    assert_eq!(bodies.len(), 2);
    assert!(Arc::ptr_eq(&bodies[0].shape, &bodies[1].shape), "the same part comes once");

    let known = hashes(&first);
    let (same, nothing) = fetch(&rig, &model, &known, &bodies);
    assert_eq!((same["bodies"].clone(), nothing.len()), (first["bodies"].clone(), 0));

    let placement = Transform { translation: [80.0, 0.0, 0.0], ..Transform::IDENTITY };
    let shift = Command::PlaceInstance { assembly, instance: moving_id, placement, grounded: false };
    rig.window.call("change_apply", json!({ "commands": [shift], "label": null }));
    let (_, changed) = fetch(&rig, &model, &known, &bodies);
    let ids: Vec<_> = changed.iter().map(|body| body.id.clone()).collect();
    assert_eq!(ids.len(), 1);
    assert!(ids[0].starts_with(&moving_id.to_string()), "{ids:?}");
    assert!(Arc::ptr_eq(&changed[0].shape, &bodies[0].shape), "only its place is sent");

    let remove = Command::DeleteInstance { assembly, instance: still_id };
    rig.window.call("change_apply", json!({ "commands": [remove], "label": null }));
    let (left, _) = fetch(&rig, &model, &known, &bodies);
    assert_eq!(hashes(&left).into_keys().collect::<Vec<_>>(), ids);
}

/// Two boxes of 30 x 20 x 10 mm on each other, so that the gap between them is 5 % of 30 mm.
#[test]
fn t_shell_26_the_ways_of_an_assembly_come_with_its_scene_when_they_are_asked_for() {
    let rig = Rig::new();
    let assembly = AssemblyId::new();
    let (below, above) = (instance(&rig, [0.0; 3]), instance(&rig, [0.0, 0.0, 10.0]));
    let ids = [below.id, above.id];
    let commands = vec![
        Command::AddAssembly { id: assembly, name: "Stack".to_owned() },
        Command::AddInstance { assembly, instance: below },
        Command::AddInstance { assembly, instance: above },
    ];
    rig.window.call("change_apply", json!({ "commands": commands, "label": null }));
    let scene =
        |model: &Value, exploded: bool| ask(&rig, json!({ "model": model, "known": {}, "exploded": exploded }), &[]);

    let model = json!({ "type": "assembly", "id": assembly });
    let (plain, bodies) = scene(&model, false);
    assert_eq!(plain["ways"], json!([]));
    let (header, same) = scene(&model, true);
    assert_eq!((&header["revision"], &header["bodies"], same), (&plain["revision"], &plain["bodies"], bodies.clone()));
    let ways: BTreeMap<String, Value> = header["ways"]
        .as_array()
        .unwrap()
        .iter()
        .map(|way| (way["beginning"].as_str().unwrap().to_owned(), way["way"].clone()))
        .collect();
    let expected = [json!([0.0, 0.0, 0.0]), json!([0.0, 0.0, 1.5])];
    assert_eq!(ways, ids.iter().map(|id| format!("{id}/")).zip(expected).collect());
    for beginning in ways.keys() {
        assert_eq!(bodies.iter().filter(|body| body.id.starts_with(beginning)).count(), 1);
    }

    let (part, _) = scene(&json!({ "type": "part", "id": rig.sample.part }), true);
    assert_eq!(part["ways"], json!([]));
    let gone = json!({ "model": { "type": "assembly", "id": AssemblyId::new() }, "known": {}, "exploded": true });
    assert_eq!(rig.window.refusal("scene_changes", gone)["code"], "NOT_FOUND");
}

#[test]
fn a_board_arrives_in_pieces_and_only_those_the_window_does_not_have() {
    let rig = Rig::new();
    let mut board = Board::new(BoardId::new(), "Main", None);
    let edge = |right| BoardOutline::Own {
        shapes: vec![Shape::Rectangle { from: Point::ORIGIN, to: Point::um(right, 30_000) }],
    };
    board.outline = edge(50_000);
    let id = board.id;
    rig.window
        .call("change_apply", json!({ "commands": [Command::AddBoard { board: Arc::new(board) }], "label": null }));
    let request = json!({ "type": "board", "board": id, "view": { "layers": ["F.Cu", "Edge.Cuts"] } });
    let first = rig.flat_scene(&request, &BTreeMap::new());
    assert!(!first.pieces.is_empty());
    let known = first.pieces.iter().map(|piece| (piece.name.clone(), piece.mark)).collect();
    assert_eq!(rig.flat_scene(&request, &known).pieces.len(), 0);

    let edits = vec![BoardEdit::SetOutline { outline: edge(60_000) }];
    rig.window.call("change_apply", json!({ "commands": [Command::EditBoard { board: id, edits }], "label": null }));
    assert!(!rig.flat_scene(&request, &known).pieces.is_empty());

    let wrong = json!({ "request": request, "known": { "edge": "not a mark" } });
    assert!(rig.window.answer("flat_scene_changes", wrong).is_err());
}
