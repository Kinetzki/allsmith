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

/// A track of MID between R1 and R2, and nothing else.
fn joined(bench: &Bench) -> Value {
    let TwoResistors { board, .. } = two_resistors(bench);
    let track = json!({ "type": "add_track", "net": "MID", "layer": "F.Cu", "points": [[10.825, 15], [19.175, 15]] });
    bench.change("edit_board", json!({ "board": board, "edits": [place("R1", 10), place("R2", 20), track] }));
    board
}

#[test]
fn t_tools_119_a_track_is_compared_with_the_current_of_its_class() {
    let bench = Bench::new();
    let board = joined(&bench);
    let on_board = item("board", &board);
    let edit = |edits: Value| bench.change("edit_board", json!({ "board": board, "edits": edits }));
    let changed = edit(json!([
        { "type": "set_class", "name": "Power", "nets": ["MID"], "current": 3 },
        { "type": "set_minimums", "warmer_by": 20 },
    ]));
    let told = bench.call("get_board", json!({ "board": board })).unwrap()["rules"].take();
    assert_eq!((&told["warmer_by"], &told["classes"][0]["class"]["current"]), (&json!(20), &json!(3.0)));
    let new = &checks(&changed, &on_board)["new"]["first"];
    assert_eq!(rules(new), ["track_too_narrow_for_current"]);
    let found =
        bench.call("get_problems", json!({ "item": on_board, "rule": "track_too_narrow_for_current" })).unwrap();
    assert_eq!((&found["total"], &found["errors"]), (&json!(1), &json!(0)), "it is a warning: {found}");
    let problem = &found["problems"][0];
    assert_eq!(problem["sizes"], json!({ "measured": 0.2, "needed": 1.026 }));
    let text = "the track of MID is 0.2 mm wide, but for 3 A it needs at least 1.026 mm to get no more than 20 K warmer \
                by IPC-2152 and IPC-2221";
    assert_eq!(problem["text"], text);

    let widen = json!({ "board": board, "tool": { "type": "widen", "nets": ["MID"] } });
    let widened = bench.change("use_board_tool", widen);
    assert_eq!(widened["summary"], json!(["1 track is wide enough for the current now"]), "{widened}");
    assert_eq!(rules(&problems(&bench, &on_board)["problems"]), [""; 0]);

    edit(json!([{ "type": "set_class", "name": "Power", "current": 5 }]));
    assert_eq!(rules(&problems(&bench, &on_board)["problems"]), ["track_too_narrow_for_current"]);
    edit(json!([{ "type": "set_class", "name": "Power", "current": null }]));
    assert_eq!(rules(&problems(&bench, &on_board)["problems"]), [""; 0]);
}

#[test]
fn t_tools_119_what_nobody_checked_is_named() {
    let bench = Bench::new();
    let board = joined(&bench);
    let not_judged = || problems(&bench, &item("board", &board))["not_judged"].take();
    let edit = |edits: Value| bench.change("edit_board", json!({ "board": board, "edits": edits }));
    let cuts = "cuts in the ground, because on a board with two layers a net class has to ask for it";
    assert_eq!(not_judged(), json!(["currents, because no net class has one", cuts]));
    edit(json!([{ "type": "set_class", "name": "Default", "current": 0.5, "needs_ground": true }]));
    let without = "cuts in the ground for tracks on F.Cu, because the layers next to them have none";
    assert_eq!(not_judged(), json!([without]));
    let ground = json!([{ "type": "connect", "net": "GND", "pins": ["R1.1", "R2.2"] }]);
    let circuit = bench.snapshot().project.circuits[0].id;
    bench.change("edit_circuit", json!({ "circuit": circuit, "edits": ground }));
    edit(json!([{ "type": "add_area", "net": "GND", "layers": ["B.Cu"] }]));
    assert_eq!(not_judged(), json!(["narrow places in the copper areas of GND"]));

    let of_circuit = problems(&bench, &item("circuit", &json!(circuit)));
    assert!(of_circuit.get("not_judged").is_none(), "{of_circuit}");
}

#[test]
fn t_tools_119_values_out_of_range_are_refused() {
    let bench = Bench::new();
    let board = joined(&bench);
    let refused = |edit: Value| bench.refused("edit_board", json!({ "board": board, "edits": [edit] }));
    let much = refused(json!({ "type": "set_class", "name": "Power", "nets": ["MID"], "current": 101 }));
    assert_eq!(much.code, "INVALID_ARGS");
    assert!(much.message.contains("current") && much.message.contains("at most 100 A"), "{}", much.message);
    let cold = refused(json!({ "type": "set_minimums", "warmer_by": 9 }));
    assert!(cold.message.contains("warmer_by") && cold.message.contains("from 10 to 100 K"), "{}", cold.message);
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
