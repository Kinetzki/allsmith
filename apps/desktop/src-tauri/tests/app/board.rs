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
fn t_shell_61_components_are_arranged_by_the_user_in_one_step() {
    let layout = Layout::new();
    let window = &layout.rig.window;
    let align = |components: Value| {
        let tool = json!({ "type": "align", "components": components, "to": "column" });
        json!({ "board": layout.board, "tool": tool })
    };
    let work = window.call("tool_use_on_board", align(json!(["R1", layout.r2])));
    assert_eq!((work["done"].as_array().unwrap().len(), &work["left_out"]), (2, &json!([])), "{work}");
    let shown = layout.rig.snapshot();
    assert_eq!(shown["undo"], json!({ "label": "Align components", "actor": "user" }));
    let missing = window.refusal("tool_use_on_board", align(json!(["R1", "R9"])));
    assert_eq!(missing["code"], "NOT_FOUND", "{missing}");
    assert_eq!(layout.rig.snapshot()["revision"], shown["revision"]);
}

#[test]
fn t_shell_61_the_window_reads_a_board_in_numbers() {
    let layout = Layout::new();
    let figures = layout.rig.window.call("query_board_figures", json!({ "board": layout.board }));
    assert_eq!((&figures["size"], &figures["components"]["front"]), (&json!([50.0, 30.0]), &json!(2)), "{figures}");
    assert_eq!((&figures["nets"][0]["net"], &figures["nets"][0]["length"]), (&json!("A"), &json!(8.35)));
}

#[test]
fn t_shell_61_the_window_asks_for_groups_that_are_wired_alike() {
    let layout = Layout::new();
    let window = &layout.rig.window;
    let ask = |components: Value| json!({ "board": layout.board, "components": components });
    let found = window.call("query_channels", ask(json!(["R1"])));
    // Only one of them is joined with its second pad.
    assert_eq!((&found["groups"], &found["unlike"][0]["what"]), (&json!([]), &json!("R2")), "{found}");
    let missing = window.refusal("query_channels", ask(json!(["R9"])));
    assert_eq!(missing["code"], "NOT_FOUND", "{missing}");
}

#[test]
fn t_shell_61_the_window_asks_for_new_names_and_for_cables() {
    let layout = Layout::new();
    let window = &layout.rig.window;
    let circuit = layout.rig.snapshot()["project"]["circuits"][0]["id"].clone();
    let change =
        |step: Value| window.call("change_draft", json!({ "circuit": circuit, "steps": [step], "label": null }));
    let ask =
        |only: Value| window.call("query_renumbered", json!({ "circuit": circuit, "order": "rows", "only": only }));
    change(json!({ "type": "change_component", "component": "R1", "reference": "R7" }));
    let new_names = ask(Value::Null);
    assert_eq!((&new_names[0]["from"], &new_names[0]["to"]), (&json!("R7"), &json!("R1")), "{new_names}");
    assert_eq!(ask(json!([])), json!([]), "none of them is meant");
    change(json!({ "type": "renumber" }));
    assert_eq!(ask(Value::Null), json!([]));

    assert_eq!(window.call("query_plugs", json!({})), json!([]));
    let plug = |component: &str| json!({ "circuit": circuit, "component": component });
    let compare = |other: &str| json!({ "one": plug("R1"), "other": plug(other), "reversed": false });
    let cable = window.call("query_cable", compare("R2"));
    assert_eq!((cable["wires"].as_array().unwrap().len(), &cable["no_plugs"]), (2, &json!(["R1", "R2"])), "{cable}");
    assert_eq!(window.refusal("query_cable", compare("R9"))["code"], "NOT_FOUND");
}

#[test]
fn t_shell_61_a_case_is_planned_and_made_around_a_board() {
    let layout = Layout::new();
    let window = &layout.rig.window;
    let before = layout.rig.snapshot();
    let ask = |choices: Value| json!({ "board": layout.board, "choices": choices });
    let plan = window.call("query_case", ask(json!({ "wall": 3 })));
    assert_eq!((&plan["sizes"]["wall"], &plan["sizes"]["gap"]), (&json!(3.0), &json!(1.0)), "{plan}");
    for command in ["query_case", "tool_make_case"] {
        let refused = window.refusal(command, ask(json!({ "wall": 0.2 })));
        assert_eq!((&refused["code"], &refused["details"]["field"]), (&json!("INVALID_ARGS"), &json!("wall")));
    }
    assert_eq!(layout.rig.snapshot(), before);

    let made = window.call("tool_make_case", ask(json!({ "wall": 3 })));
    assert_eq!(made["plan"], plan);
    let after = layout.rig.snapshot();
    assert_eq!(after["undo"], json!({ "label": "Add case", "actor": "user" }));
    let newest = |list: &str| after["project"][list].as_array().unwrap().last().unwrap()["id"].clone();
    assert_eq!((&made["lid"], &made["assembly"]), (&newest("parts"), &newest("assemblies")));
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
