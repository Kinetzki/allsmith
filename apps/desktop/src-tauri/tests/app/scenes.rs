use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

use allsmith_doc_model::{AssemblyId, BoardId, Command, Instance, InstanceId, Member, PartId, Transform};
use allsmith_electronics_model::{Board, BoardEdit, BoardOutline, Placement, Point, Shape, testing::Sample};
use allsmith_mesh_data::{SceneBody, SceneShape, ShapeKey, decode_scene};
use allsmith_session::testing::samples::electronics;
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
fn t_shell_46_a_board_by_itself_comes_in_bodies_and_only_new_ones_are_sent() {
    let rig = Rig::new();
    let apply =
        |commands: Vec<Command>| rig.window.call("change_apply", json!({ "commands": commands, "label": null }));
    let sample = Sample::new().with("R", &["R1", "R2"]);
    let board = sample.board();
    let id = board.id;
    let first_place = Placement::clone(&board.placements[0]);
    apply(electronics(&sample, board));
    let model = json!({ "type": "board", "id": id });
    let (header, bodies) = ask(&rig, json!({ "model": model, "known": {}, "exploded": true }), &[]);
    let [r1, r2] = ["R1", "R2"].map(|reference| format!("component:{}:0", sample.id_of(reference)));
    let names = [format!("{id}:0"), r1.clone(), r2.clone()];
    let ids = |bodies: &[SceneBody]| bodies.iter().map(|body| body.id.clone()).collect::<Vec<_>>();
    assert_eq!(ids(&bodies), names);
    assert_eq!((&header["revision"], &header["ways"]), (&rig.snapshot()["revision"], &json!([])));

    let known = hashes(&header);
    let place = BoardEdit::Place { placement: Placement { at: Point::um(12_000, 9_000), ..first_place } };
    let outcome = apply(vec![Command::EditBoard { board: id, edits: vec![place] }]);
    let (later, changed) = fetch(&rig, &model, &known, &bodies);
    assert_eq!(later["revision"], outcome["revision"]);
    assert_eq!(hashes(&later).len(), 3);
    assert_eq!(ids(&changed), [names[0].clone(), r1], "its pads are painted onto the plate");

    let (assembly, on_board) = (AssemblyId::new(), Instance { member: Member::Board(id), ..instance(&rig, [0.0; 3]) });
    let beginning = format!("{}/", on_board.id);
    apply(vec![
        Command::AddAssembly { id: assembly, name: "Lamp".to_owned() },
        Command::AddInstance { assembly, instance: on_board },
    ]);
    let (_, in_assembly) = fetch(&rig, &json!({ "type": "assembly", "id": assembly }), &known, &bodies);
    assert_eq!(ids(&in_assembly), names.map(|name| format!("{beginning}{name}")));

    apply(vec![Command::DeleteBoard { board: id }]);
    let gone = json!({ "model": model, "known": known, "exploded": false });
    assert_eq!(rig.window.refusal("scene_changes", gone)["code"], "NOT_FOUND");
}

#[test]
fn t_shell_47_a_board_says_why_it_has_no_body_and_which_components_have_no_shape() {
    let rig = Rig::new();
    let apply =
        |commands: Vec<Command>| rig.window.call("change_apply", json!({ "commands": commands, "label": null }));
    let sample = Sample::new().with("R", &["R1", "R2"]);
    let board = sample.board();
    let id = board.id;
    apply(electronics(&sample, board));
    let model = json!({ "type": "board", "id": id });
    let header = || ask(&rig, json!({ "model": model, "known": {}, "exploded": false }), &[]).0;
    let boxes = |model: &Value| rig.window.call("query_boxed_components", json!({ "model": model }));
    let boxed = |reference: &str| {
        let component = json!({ "item": format!("component:{}", sample.id_of(reference)), "reference": reference });
        let reason = "its footprint has no 3D shape";
        json!({
            "instance": null,
            "component": component,
            "reason": reason,
            "is_loading": false,
            "is_height_known": true,
            "usual_height": null,
            "is_similar": false,
        })
    };
    assert_eq!(header()["without_body"], Value::Null);
    assert_eq!(boxes(&model), json!([boxed("R1"), boxed("R2")]));

    let edits = vec![BoardEdit::SetOutline { outline: BoardOutline::None }];
    apply(vec![Command::EditBoard { board: id, edits }]);
    let empty = header();
    assert_eq!((&empty["bodies"], boxes(&model)), (&json!([]), json!([])));
    let reason = empty["without_body"].as_str().unwrap();
    assert!(reason.contains("none has been drawn yet"), "{reason}");

    assert_eq!(boxes(&json!({ "type": "part", "id": PartId::new() })), json!([]));
    let gone = json!({ "model": { "type": "board", "id": BoardId::new() } });
    assert_eq!(rig.window.refusal("query_boxed_components", gone)["code"], "NOT_FOUND");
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
