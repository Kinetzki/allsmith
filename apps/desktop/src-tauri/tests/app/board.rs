//! Working on a board in the window.

use std::collections::BTreeMap;

use allsmith_electronics_model::{
    CopperLayer, Point,
    testing::{Sample, track},
};
use allsmith_session::testing::samples::electronics;
use serde_json::{Value, json};

use crate::support::Rig;

/// R1 and R2, whose connection is laid.
struct Layout {
    rig: Rig,
    board: Value,
    r2: String,
}

impl Layout {
    fn new() -> Self {
        let sample = Sample::new().with("R", &["R1", "R2"]).connect("A", &[("R1", "2"), ("R2", "1")]);
        let mut board = sample.board();
        board.tracks = track("A", CopperLayer::FRONT, &[Point::um(10_825, 15_000), Point::um(19_175, 15_000)]);
        let (id, r2) = (json!(board.id), format!("component:{}", sample.id_of("R2")));
        let rig = Rig::new();
        rig.window.call("change_apply", json!({ "commands": electronics(&sample, board), "label": null }));
        Self { rig, board: id, r2 }
    }

    fn view(&self) -> Value {
        json!({ "type": "board", "board": self.board, "view": { "layers": ["F.Cu", "B.Cu", "Edge.Cuts"] } })
    }

    fn open_connections(&self) -> usize {
        let item = serde_json::from_value(json!({ "type": "board", "id": self.board })).unwrap();
        let problems = self.rig.window.session().view().settled_problems(item).unwrap().problems;
        problems.iter().filter(|problem| problem.rule == "unconnected_items").count()
    }
}

#[test]
fn t_seam_48_board_lines_and_problems_follow_a_dragged_component() {
    let layout = Layout::new();
    let window = &layout.rig.window;
    let before = layout.rig.flat_scene(&layout.view(), &BTreeMap::new());
    let known: BTreeMap<_, _> = before.pieces.iter().map(|piece| (piece.name.clone(), piece.mark)).collect();
    assert!(!known.contains_key("open connections"), "{:?}", known.keys());
    assert_eq!(layout.open_connections(), 0);

    let lifted = window.call("query_lifted", json!({ "board": layout.board, "items": [layout.r2] }));
    assert_eq!((&lifted["at"], &lifted["middle"]), (&json!([20.0, 15.0]), &json!([20.0, 15.0])));
    assert_eq!(lifted["lines"].as_array().unwrap().len(), 1, "to the track that stays: {lifted}");

    let motion = json!({ "around": lifted["middle"], "turn": 90, "by": [5.0, 3.0] });
    let request = json!({ "board": layout.board, "items": [layout.r2], "motion": motion, "label": "Move component" });
    window.call("change_move", request);
    let after = layout.rig.flat_scene(&layout.view(), &known);
    let changed: Vec<_> = after.pieces.iter().map(|piece| piece.name.as_str()).collect();
    assert!(changed.contains(&"open connections"), "{changed:?}");
    assert!(!changed.contains(&"Edge.Cuts/outline"), "{changed:?}");
    assert_eq!(layout.open_connections(), 1);
    let shown = layout.rig.snapshot();
    assert_eq!(shown["undo"], json!({ "label": "Move component", "actor": "user" }));
    let places = shown["project"]["boards"][0]["placements"].as_array().unwrap().clone();
    assert_eq!((&places[1]["at"], &places[1]["angle"]), (&json!([25.0, 18.0]), &json!(90.0)));

    window.call("change_undo", json!({}));
    assert_eq!(layout.open_connections(), 0);
}

#[test]
fn the_nets_of_several_things_come_in_their_order() {
    let layout = Layout::new();
    let state =
        layout.rig.window.session().view().board(serde_json::from_value(layout.board.clone()).unwrap()).unwrap();
    let track = format!("track:{}", state.board.tracks[0].id);
    let ask = |items: Value| json!({ "request": layout.view(), "items": items });
    let nets = layout.rig.window.call("query_nets", ask(json!([track, layout.r2, track])));
    assert_eq!(nets, json!(["A", null, "A"]));
    let unknown = layout.rig.window.refusal("query_nets", ask(json!([track, "nothing"])));
    assert_eq!(unknown["code"], "INVALID_ARGS");
}

#[test]
fn the_window_learns_what_jlcpcb_can_solder() {
    let layout = Layout::new();
    let window = &layout.rig.window;
    let ask = |despite_problems: bool| json!({ "board": layout.board, "despiteProblems": despite_problems });
    let kinds = window.call("query_jlcpcb_kinds", ask(true));
    let part = json!({ "item": layout.r2, "reference": "R2", "is_soldered": true });
    assert_eq!((kinds.as_array().unwrap().len(), &kinds[0]["parts"][1]), (1, &part), "{kinds}");
    let refused = window.refusal("query_jlcpcb_kinds", ask(false));
    assert_eq!(refused["code"], "BOARD_HAS_PROBLEMS", "two pins of the circuit are open");
}

#[test]
fn the_track_tool_answers_the_window() {
    let layout = Layout::new();
    let ask = |start: Value, pointer: Value| {
        let request = json!({ "start": start, "pointer": pointer, "layer": "F.Cu", "grid": 0.1, "reach": 0.1 });
        layout.rig.window.call("query_track", json!({ "board": layout.board, "request": request }))
    };
    let begin = ask(Value::Null, json!([20.9, 15.0]));
    assert_eq!(begin["start"]["at"], json!([20.825, 15.0]), "{begin}");
    assert!(begin["start"]["item"].as_str().unwrap().starts_with("pad:"));
    assert_eq!(begin["tracks"], json!([]));
    let shown = ask(begin["start"]["at"].clone(), json!([30.0, 20.0]));
    assert_eq!(shown["end"], json!({ "at": [30.0, 20.0], "item": null }));
    assert_eq!((shown["tracks"].as_array().unwrap().len(), &shown["problems"]), (2, &json!([])));
}
