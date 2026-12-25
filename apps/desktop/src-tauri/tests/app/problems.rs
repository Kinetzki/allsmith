//! What the checks find, on its way to the window and back.

use allsmith_electronics_model::testing::Sample;
use allsmith_session::testing::samples::electronics;
use serde_json::{Value, json};

use crate::support::Rig;

/// R1 and R2 are connected in the schematic and not yet on the board.
struct Board {
    rig: Rig,
    circuit: Value,
    board: Value,
}

impl Board {
    fn new() -> Self {
        let sample = Sample::new().with("R", &["R1", "R2"]).connect("A", &[("R1", "1"), ("R2", "1")]);
        let board = sample.board();
        let circuit = json!({ "type": "circuit", "id": sample.circuit.id });
        let checked = json!({ "type": "board", "id": board.id });
        let rig = Rig::new();
        rig.window.call("change_apply", json!({ "commands": electronics(&sample, board), "label": null }));
        Self { rig, circuit, board: checked }
    }

    /// Of the current version.
    fn problems(&self) -> Vec<Value> {
        let id = serde_json::from_value(self.board.clone()).unwrap();
        self.rig.window.session().view().settled_problems(id).unwrap();
        let answer = self.rig.window.call("query_problems", json!({ "item": self.board }));
        assert_eq!(answer["is_settled"], true);
        answer["problems"].as_array().unwrap().clone()
    }

    fn counts(&self, item: &Value) -> Value {
        let all = self.rig.window.call("query_problem_counts", json!({}));
        all.as_array().unwrap().iter().find(|counts| counts["item"] == *item).unwrap().clone()
    }
}

#[test]
fn problems_are_listed_accepted_with_a_note_and_taken_back() {
    let bench = Board::new();
    let open = bench.problems().into_iter().find(|problem| problem["rule"] == "unconnected_items").unwrap();
    assert_eq!(
        (&open["severity"], &open["title"], &open["note"]),
        (&json!("error"), &json!("Open connection"), &Value::Null)
    );
    let before = bench.counts(&bench.board);
    assert_eq!((&before["accepted"], &before["is_settled"]), (&json!(0), &json!(true)));
    assert!(bench.counts(&bench.circuit)["errors"].is_u64());

    let mut named = json!({ "item": bench.board, "rule": open["rule"], "items": open["items"] });
    let taking_back = named.clone();
    named["note"] = json!("A wire follows later");
    bench.rig.window.call("change_accept_problem", named.clone());
    let noted: Vec<_> = bench.problems().into_iter().filter(|problem| !problem["note"].is_null()).collect();
    assert_eq!((noted.len(), &noted[0]["note"], &noted[0]["items"]), (1, &named["note"], &open["items"]));
    let after = bench.counts(&bench.board);
    assert_eq!(
        (after["errors"].as_u64(), &after["accepted"]),
        (before["errors"].as_u64().map(|count| count - 1), &json!(1))
    );
    assert_eq!(bench.rig.snapshot()["undo"]["label"], "Accept problem");

    bench.rig.window.call("change_take_back_accepted", taking_back);
    assert_eq!(bench.counts(&bench.board)["accepted"], 0);
    named["items"] = json!([]);
    assert_eq!(bench.rig.window.refusal("change_accept_problem", named)["code"], "NOT_FOUND");
}

#[test]
fn a_board_with_errors_is_refused_before_the_user_picks_a_file() {
    let bench = Board::new();
    let target = json!({ "type": "board", "id": bench.board["id"] });
    let export = json!({ "target": target, "format": "fabrication", "despiteProblems": false });
    // Would wait for the file dialog if it came first.
    let refused = bench.rig.window.refusal("exchange_export", export);
    assert_eq!(refused["code"], "BOARD_HAS_PROBLEMS", "{refused}");
    assert_eq!(
        refused["details"]["total"],
        bench.counts(&bench.board)["errors"].as_u64().unwrap()
            + bench.counts(&bench.circuit)["errors"].as_u64().unwrap()
    );
}
