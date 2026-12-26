//! What the checks find, as agents read it.

use allsmith_session::CheckedItem;
use serde_json::{Value, json};

use crate::{
    electronics::{TwoResistors, two_resistors},
    support::Bench,
};

fn item(kind: &str, id: &Value) -> Value {
    json!({ "type": kind, "id": id })
}

fn place(reference: &str, x: i32) -> Value {
    json!({ "type": "place", "component": reference, "at": [x, 15] })
}

fn problems(bench: &Bench, item: &Value) -> Value {
    bench.call("get_problems", json!({ "item": item })).unwrap()
}

/// What the reply to a change says about one circuit or board.
fn checks<'a>(reply: &'a Value, item: &Value) -> &'a Value {
    reply["checks"].as_array().unwrap().iter().find(|checks| checks["item"] == *item).unwrap()
}

fn rules(problems: &Value) -> Vec<&str> {
    problems.as_array().unwrap().iter().map(|problem| problem["rule"].as_str().unwrap()).collect()
}

#[test]
fn t_tools_08_problems_are_counted_listed_and_picked_by_rule() {
    let bench = Bench::new();
    let TwoResistors { circuit, board } = two_resistors(&bench);
    let board = item("board", &board);
    let all = problems(&bench, &board);
    assert_eq!((&all["revision"], &all["errors"], &all["accepted"]), (&json!(bench.revision()), &json!(3), &json!(0)));
    let mut found = rules(&all["problems"]);
    found.sort_unstable();
    assert_eq!(found, ["not_placed", "not_placed", "unconnected_items"]);
    let not_placed = json!({ "rule": "not_placed", "title": "Component without a place", "count": 2 });
    assert!(all["rules"].as_array().unwrap().contains(&not_placed), "{}", all["rules"]);

    let some = bench.call("get_problems", json!({ "item": board, "rule": "not_placed" })).unwrap();
    assert_eq!((rules(&some["problems"]), &some["total"]), (vec!["not_placed"; 2], &json!(2)));
    assert_eq!(some["errors"], 3, "the counts are about the whole board");
    let first = &some["problems"][0];
    assert!(
        first["text"].as_str().unwrap().contains("R1") && first["items"][0].as_str().unwrap().starts_with("component:")
    );
    assert!(first.get("sizes").is_none() && first.get("title").is_none(), "only what applies: {first}");

    let circuit = problems(&bench, &item("circuit", &circuit));
    assert_eq!(rules(&circuit["problems"]), ["pin_not_connected"; 2], "R1.1 and R2.2");
}

#[test]
fn t_tools_08_a_change_tells_what_it_made_wrong_and_what_is_left() {
    let bench = Bench::new();
    let TwoResistors { circuit, board } = two_resistors(&bench);
    let on_board = item("board", &board);
    let edit = |edits: Value| bench.change("edit_board", json!({ "board": board, "edits": edits }));
    let apart = edit(json!([place("R1", 10), place("R2", 20)]));
    let found = checks(&apart, &on_board);
    assert_eq!((&found["errors"], &found["new"]["total"]), (&json!(1), &json!(0)), "only the open connection is left");

    let together = edit(json!([place("R2", 11)]));
    let new = &checks(&together, &on_board)["new"];
    assert!(rules(&new["first"]).contains(&"courtyards_overlap"), "{new}");
    let again = edit(json!([{ "type": "add_text", "text": "x", "at": [40, 5] }]));
    assert_eq!(checks(&again, &on_board)["new"]["total"], 0, "known by now");

    // The board has to say something about a change of its schematic as well.
    let edits = json!([{ "type": "connect", "net": "GND", "pins": ["R1.1", "R2.2"] }]);
    let connected = bench.change("edit_circuit", json!({ "circuit": circuit, "edits": edits }));
    assert_eq!(checks(&connected, &item("circuit", &circuit))["errors"], 0);
    assert!(rules(&checks(&connected, &on_board)["new"]["first"]).contains(&"unconnected_items"));
}

#[test]
fn t_tools_08_a_track_that_breaks_a_rule_is_refused_with_the_edit_that_laid_it() {
    let bench = Bench::new();
    let TwoResistors { circuit, board } = two_resistors(&bench);
    let edits = json!([{ "type": "connect", "net": "GND", "pins": ["R1.1", "R2.2"] }]);
    bench.change("edit_circuit", json!({ "circuit": circuit, "edits": edits }));
    bench.change("edit_board", json!({ "board": board, "edits": [place("R1", 10), place("R2", 20)] }));
    let track = |points: Value| json!({ "type": "add_track", "net": "MID", "layer": "F.Cu", "points": points });
    let fine = track(json!([[10.825, 15], [19.175, 15]]));
    let through_a_pad = track(json!([[10.825, 15], [9.175, 15]]));
    let refused = bench.refused("edit_board", json!({ "board": board, "edits": [fine, through_a_pad] }));
    assert_eq!(refused.code, "RULE_BROKEN", "{refused}");
    let problem = &refused.details["problems"][0];
    assert_eq!((&problem["edit"], &problem["rule"]), (&json!(1), &json!("shorting_items")), "{problem}");
    assert_eq!(problem["sizes"], json!({ "measured": 0.0, "needed": 0.2 }));
    assert!(problem["text"].as_str().unwrap().contains("R1"), "{problem}");
}

#[test]
fn t_tools_08_accepted_problems_are_told_apart() {
    let bench = Bench::new();
    let TwoResistors { board, .. } = two_resistors(&bench);
    let id: CheckedItem = serde_json::from_value(item("board", &board)).unwrap();
    let known = bench.session.view().settled_problems(id).unwrap().problems;
    let one = known.iter().find(|problem| problem.rule == "not_placed").unwrap();
    bench.session.accept_problem(id, &one.rule, &one.items, "Later".to_owned()).unwrap();

    let all = problems(&bench, &item("board", &board));
    assert_eq!((&all["errors"], &all["accepted"], &all["total"]), (&json!(2), &json!(1), &json!(3)));
    let noted: Vec<_> =
        all["problems"].as_array().unwrap().iter().filter(|problem| problem["note"] == "Later").collect();
    assert_eq!((noted.len(), &noted[0]["rule"]), (1, &json!("not_placed")));
    let count = all["rules"].as_array().unwrap().iter().find(|rule| rule["rule"] == "not_placed").unwrap();
    assert_eq!(count["count"], 1, "the accepted one does not count");
}

#[test]
fn t_tools_09_a_misspelt_rule_is_not_an_empty_list() {
    let bench = Bench::new();
    let TwoResistors { circuit, board } = two_resistors(&bench);
    let ask = |item: Value, rule: &str| bench.call("get_problems", json!({ "item": item, "rule": rule })).unwrap_err();
    let refused = ask(item("board", &board), "clearence");
    assert_eq!(refused.code, "INVALID_ARGS");
    assert!(refused.message.contains("clearance, shorting_items"), "{}", refused.message);
    assert!(ask(item("circuit", &circuit), "clearance").message.contains("pin_to_pin"));
    assert_eq!(ask(item("board", &circuit), "clearance").code, "NOT_FOUND");
}

#[test]
fn t_tools_13_a_script_reads_problems_and_its_reply_tells_the_new_ones() {
    let bench = Bench::new();
    let TwoResistors { board, .. } = two_resistors(&bench);
    let before = bench.snapshot().project.clone();
    let code = format!(
        "
        const board = {board};
        const count = () => design.get_problems({{ item: {{ type: 'board', id: board }}, rule: 'not_placed' }}).total;
        const place = (component, x) => ({{ type: 'place', component, at: [x, 15] }});
        const first = count();
        const reply = design.edit_board({{ board, edits: [place('R1', 10), place('R2', 11)] }});
        return [first, count(), 'checks' in reply];
        "
    );
    let ran = bench.change("run_script", json!({ "code": code }));
    assert_eq!(ran["result"], json!([2, 0, false]), "a script asks for the checks when it wants them");
    let new = &checks(&ran, &item("board", &board))["new"];
    assert!(rules(&new["first"]).contains(&"courtyards_overlap"), "{new}");
    bench.change("undo", json!({}));
    assert_eq!(bench.snapshot().project, before, "one undo step");
}

#[test]
fn t_tools_13_a_script_opens_no_kicad_project_exports_nothing_and_takes_no_pictures() {
    let bench = Bench::new();
    bench.add_kicad_project();
    let board = two_resistors(&bench).board;
    for call in [
        "design.import_kicad({ path: 'vendor/blinker/blinker.kicad_pro' })".to_owned(),
        format!(
            "design.export_file({{ item: {{ type: 'board', id: {board} }}, format: 'fabrication', path: 'a.zip' }})"
        ),
        format!("design.render_sheet({{ item: {{ type: 'board', id: {board} }} }})"),
    ] {
        let refused = bench.refused("run_script", json!({ "code": call }));
        assert_eq!(refused.code, "SCRIPT_ERROR", "{call}: {refused}");
        assert!(refused.message.contains("scripts cannot use"), "{call}: {refused}");
    }
}
