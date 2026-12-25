use std::{collections::BTreeMap, path::Path, sync::Arc};

use allsmith_doc_model::{BoardId, Command};
use allsmith_electronics_model::{Board, BoardEdit, BoardOutline, CopperLayer, Point, Shape, testing::track};
use allsmith_flat_scene::SceneUpdate;
use serde_json::{Value, json};

use crate::support::Rig;

const ROWS: i64 = 40;
const PIECES_IN_A_ROW: i64 = 50;

/// The same tracks on both sides.
fn board_full_of_tracks() -> Board {
    let mut board = Board::new(BoardId::new(), "Main", None);
    board.outline =
        BoardOutline::Own { shapes: vec![Shape::Rectangle { from: Point::ORIGIN, to: Point::um(210_000, 170_000) }] };
    let row = |row: i64| -> Vec<Point> {
        (0..=PIECES_IN_A_ROW).map(|column| Point::um(5_000 + column * 4_000, 5_000 + row * 4_000)).collect()
    };
    let side = |layer| (0..ROWS).flat_map(move |index| track(&format!("{layer}{index}"), layer, &row(index)));
    board.tracks = side(CopperLayer::FRONT).chain(side(CopperLayer::BACK)).collect();
    board
}

fn apply(rig: &Rig, command: Command) {
    rig.window.call("change_apply", json!({ "commands": [command], "label": null }));
}

fn update(rig: &Rig, known: Option<u64>) -> Value {
    rig.window.call("query_snapshot", json!({ "known": known }))
}

fn revision(update: &Value) -> Option<u64> {
    update["snapshot"]["revision"].as_u64()
}

fn names<'a>(update: &'a Value, list: &str) -> Vec<&'a str> {
    update["snapshot"]["project"][list].as_array().unwrap().iter().map(|each| each["name"].as_str().unwrap()).collect()
}

fn pieces(update: &SceneUpdate) -> Vec<&str> {
    update.pieces.iter().map(|piece| piece.name.as_str()).collect()
}

#[test]
fn t_shell_06_only_the_changed_document_and_the_changed_pieces_reach_the_window() {
    let rig = Rig::new();
    let board = board_full_of_tracks();
    let id = board.id;
    apply(&rig, Command::AddBoard { board: Arc::new(board) });
    let all = update(&rig, None);
    assert_eq!((names(&all, "parts"), names(&all, "boards")), (vec!["Base"], vec!["Main"]));
    let request = json!({ "type": "board", "board": id, "view": { "layers": ["F.Cu", "B.Cu", "Edge.Cuts"] } });
    let whole = rig.flat_scene(&request, &BTreeMap::new());
    assert_eq!(pieces(&whole), ["B.Cu/tracks", "F.Cu/tracks", "Edge.Cuts/outline"]);
    let known = whole.pieces.iter().map(|piece| (piece.name.clone(), piece.mark)).collect();

    rig.window.call("change_apply", rig.rename("Lid"));
    let renamed = update(&rig, revision(&all));
    assert_eq!((names(&renamed, "parts"), names(&renamed, "boards")), (vec!["Lid"], vec![]));
    assert_eq!(renamed["documents"], all["documents"]);
    assert_eq!(pieces(&rig.flat_scene(&request, &known)), Vec::<&str>::new());

    let tracks = track("F.Cu0", CopperLayer::FRONT, &[Point::um(5_000, 5_000), Point::um(5_000, 7_000)]);
    let tracks = tracks.iter().map(|track| (**track).clone()).collect();
    apply(&rig, Command::EditBoard { board: id, edits: vec![BoardEdit::Lay { tracks, vias: vec![] }] });
    let laid = update(&rig, revision(&renamed));
    assert_eq!((names(&laid, "parts"), names(&laid, "boards")), (vec![], vec!["Main"]));
    assert_eq!(laid["snapshot"]["parts"], json!({}));
    assert_eq!(pieces(&rig.flat_scene(&request, &known)), ["F.Cu/tracks"]);
}

#[test]
fn t_shell_06_documents_that_are_gone_are_no_longer_listed() {
    let rig = Rig::new();
    let board = Board::new(BoardId::new(), "Main", None);
    apply(&rig, Command::AddBoard { board: Arc::new(board) });
    let before = update(&rig, None);
    rig.window.call("change_undo", json!({}));
    let after = update(&rig, revision(&before));
    assert_eq!(after["documents"]["boards"], json!([]));
    assert_eq!(after["documents"]["parts"], json!([rig.sample.part]));
    assert_eq!(after["snapshot"]["project"]["parts"], json!([]));
}

#[test]
fn t_shell_06_a_window_without_the_latest_version_gets_everything() {
    let rig = Rig::new();
    let first = update(&rig, None);
    rig.window.call("change_apply", rig.rename("Lid"));
    let second = update(&rig, revision(&first));
    assert_eq!(names(&second, "parts"), ["Lid"]);
    for known in [None, revision(&first), Some(u64::MAX)] {
        assert_eq!(names(&update(&rig, known), "parts"), ["Lid"], "{known:?}");
    }
    assert_eq!(names(&update(&rig, revision(&second)), "parts"), Vec::<&str>::new());
    rig.window.call("project_save", json!({}));
    let reopened = rig.window.call("project_reload", json!({}));
    assert_eq!(reopened["folder"].as_str().map(Path::new), Some(Path::new(&rig.folder)));
    let known = rig.window.session().snapshot().revision;
    assert_eq!(names(&update(&rig, Some(known)), "parts"), ["Lid"], "another opening of the project");
}
