//! What takes many edits on a board, with one call.

use serde_json::{Value, json};

use crate::{
    electronics::{TwoResistors, place, two_resistors},
    support::Bench,
};

/// R1 and R2 on a board of 50 by 30 mm, 10 mm apart. Their courtyards are 2.96 by 1.46 mm.
fn side_by_side(bench: &Bench) -> Value {
    let TwoResistors { board, .. } = two_resistors(bench);
    let edits = [place("R1", [10.0, 15.0]), place("R2", [20.0, 15.0])];
    bench.change("edit_board", json!({ "board": board, "edits": edits }));
    board
}

fn work(board: &Value, tool: Value) -> Value {
    json!({ "board": board, "tool": tool })
}

#[test]
fn t_tools_117_the_reply_says_where_components_stand_now() {
    let bench = Bench::new();
    let board = side_by_side(&bench);
    let circle = json!({ "type": "circle", "components": ["R1", "r2"], "center": [25, 15], "radius": 5 });
    let reply = bench.change("use_board_tool", work(&board, circle));
    let places = json!([
        { "component": "R1", "at": [30.0, 15.0], "angle": 0.0 },
        { "component": "R2", "at": [20.0, 15.0], "angle": 180.0 },
    ]);
    assert_eq!(reply["done"], json!({ "total": 2, "first": places }), "{reply}");
    assert_eq!(["left_out", "to_check", "not_judged"].map(|list| &reply[list]), [&json!([]); 3], "{reply}");
    assert_eq!((&reply["open_connections"], &reply["checks"][0]["item"]["id"]), (&json!(1), &board), "{reply}");
    assert_eq!(bench.snapshot().undo.as_ref().unwrap().label, "Set on circle");
}

#[test]
fn t_tools_117_what_was_locked_and_what_overlaps_is_named() {
    let bench = Bench::new();
    let board = side_by_side(&bench);
    let lock = json!([{ "type": "place", "component": "R1", "at": [10, 15], "locked": true }]);
    bench.change("edit_board", json!({ "board": board, "edits": lock }));
    let column = json!({ "type": "align", "components": ["R1", "R2"], "to": "column" });
    let reply = bench.change("use_board_tool", work(&board, column.clone()));
    let sentences = |list: &str| -> Vec<String> {
        let first = reply[list]["first"].as_array().unwrap();
        first.iter().map(|one| [&one["what"], &one["reason"]].map(|text| text.as_str().unwrap()).join(" ")).collect()
    };
    assert_eq!(reply["done"]["first"], json!([{ "component": "R2", "at": [10.0, 15.0], "angle": 0.0 }]));
    assert_eq!(sentences("left_out"), ["R1 is locked and stays where it is"]);
    assert_eq!(sentences("to_check"), ["R2 and R1 overlap"]);

    let revision = bench.revision();
    let again = bench.change("use_board_tool", work(&board, column));
    assert_eq!((&again["revision"], &again["done"]["total"]), (&json!(revision), &json!(0)), "{again}");
}

#[test]
fn t_tools_117_a_component_that_is_not_there_is_refused() {
    let bench = Bench::new();
    let board = side_by_side(&bench);
    let align = |components: Value| work(&board, json!({ "type": "align", "components": components, "to": "left" }));
    let missing = bench.refused("use_board_tool", align(json!(["R1", "R9"])));
    assert_eq!((missing.code.as_str(), &missing.details["id"]), ("NOT_FOUND", &json!("R9")), "{missing}");
    let alone = bench.refused("use_board_tool", align(json!(["R1"])));
    assert_eq!((alone.code.as_str(), &alone.details["field"]), ("INVALID_ARGS", &json!("components")), "{alone}");
}

#[test]
fn t_tools_117_several_calls_of_a_script_are_one_undo_step() {
    let bench = Bench::new();
    let board = side_by_side(&bench);
    let before = bench.snapshot().project.clone();
    let code = format!(
        "const use = (tool) => design.use_board_tool({{ board: {board}, tool }}).done.first;
         use({{ type: 'align', components: ['R1', 'R2'], to: 'column' }});
         return use({{ type: 'grid', components: ['R1', 'R2'], columns: 1, down: 4, at: [30, 20] }});"
    );
    let ran = bench.change("run_script", json!({ "code": code }));
    let places =
        [("R1", 20), ("R2", 16)].map(|(reference, y)| json!({ "component": reference, "at": [30, y], "angle": 0 }));
    assert_eq!(ran["result"], json!(places), "{ran}");
    bench.change("undo", json!({}));
    assert_eq!(bench.snapshot().project, before);
}

/// The same with GND on the outer pads and in areas on both sides.
fn with_ground(bench: &Bench) -> Value {
    let TwoResistors { board, circuit } = two_resistors(bench);
    let ground = json!([{ "type": "connect", "net": "GND", "pins": ["R1.1", "R2.2"] }]);
    bench.change("edit_circuit", json!({ "circuit": circuit, "edits": ground }));
    let edits = [
        place("R1", [10.0, 15.0]),
        place("R2", [20.0, 15.0]),
        json!({ "type": "add_area", "net": "GND", "layers": ["F.Cu", "B.Cu"] }),
    ];
    bench.change("edit_board", json!({ "board": board, "edits": edits }));
    board
}

fn listed(bench: &Bench, board: &Value, list: &str) -> Value {
    bench.call("get_board", json!({ "board": board, "list": list })).unwrap()
}

fn lay_track(bench: &Bench, board: &Value, points: Value) {
    let track = json!([{ "type": "add_track", "net": "MID", "layer": "F.Cu", "points": points }]);
    bench.change("edit_board", json!({ "board": board, "edits": track }));
}

#[test]
fn t_tools_118_stitching_counts_its_vias_and_the_places_without_one() {
    let bench = Bench::new();
    let board = with_ground(&bench);
    let stitch = json!({ "type": "stitch", "net": "GND", "spacing": 2 });
    let reply = bench.change("use_board_tool", work(&board, stitch.clone()));
    // 25 by 15 places without the four at the pads.
    assert_eq!((&reply["summary"], &reply["left_out"]), (&json!(["371 vias of GND were added"]), &json!([])));
    let first = reply["done"]["first"].as_array().unwrap();
    assert_eq!((&reply["done"]["total"], first.len()), (&json!(371), 50));
    assert!(first.iter().all(|item| item.as_str().unwrap().starts_with("via:")), "{reply}");
    assert_eq!(reply["to_check"]["first"][0]["what"], "the board", "it has many holes for its size: {reply}");
    assert_eq!(listed(&bench, &board, "vias")["total"], json!(371));
    assert_eq!(bench.snapshot().undo.as_ref().unwrap().label, "Stitch with vias");

    let again = bench.change("use_board_tool", work(&board, stitch));
    assert_eq!((&again["done"]["total"], &again["summary"][0]), (&json!(0), &json!("No via of GND was added")));
    let there = json!({ "items": [], "what": "371 places", "reason": "have a via or a pin of GND nearby already" });
    assert_eq!(again["left_out"], json!({ "total": 1, "first": [there] }));
}

#[test]
fn t_tools_118_cleaning_up_tells_what_went() {
    let bench = Bench::new();
    let board = side_by_side(&bench);
    let line = json!([[10.825, 15], [19.175, 15]]);
    lay_track(&bench, &board, line.clone());
    lay_track(&bench, &board, line);
    lay_track(&bench, &board, json!([[15, 15], [15, 20], [18, 20]]));
    let reply = bench.change("use_board_tool", work(&board, json!({ "type": "clean_up" })));
    assert_eq!(reply["summary"], json!(["1 doubled track was removed", "2 tracks that led nowhere were removed"]));
    assert_eq!((&reply["done"], &reply["left_out"]), (&json!({ "total": 0, "first": [] }), &json!([])), "{reply}");
    assert_eq!(listed(&bench, &board, "tracks")["total"], json!(1));
    bench.change("undo", json!({}));
    assert_eq!(listed(&bench, &board, "tracks")["total"], json!(4));
}

#[test]
fn t_tools_118_widening_names_what_stays_narrower() {
    let bench = Bench::new();
    let board = with_ground(&bench);
    lay_track(&bench, &board, json!([[10.825, 15], [19.175, 15]]));
    let track = listed(&bench, &board, "tracks")["tracks"][0]["item"].take();
    let widen = |width: f64| work(&board, json!({ "type": "widen", "nets": ["MID"], "width": width }));
    let reply = bench.change("use_board_tool", widen(1.0));
    assert_eq!((&reply["summary"], &reply["left_out"]), (&json!(["1 track is 1 mm wide now"]), &json!([])), "{reply}");

    // The outer pads of both resistors begin 1.25 mm beside its ends, and 0.2 mm have to stay free.
    let reply = bench.change("use_board_tool", widen(2.52));
    assert_eq!(reply["done"], json!({ "total": 1, "first": [track] }), "{reply}");
    assert_eq!(reply["summary"], json!(["1 track is wider than before, but less than 2.52 mm"]));
    let reason = "is 2.07 mm wide, because more would come too close to copper of another net";
    let narrower = json!({ "items": [track], "what": "1 track", "reason": reason });
    assert_eq!(reply["left_out"], json!({ "total": 1, "first": [narrower] }));

    let mut late = widen(0.5);
    late["base_revision"] = json!(bench.revision() - 1);
    let refused = bench.call("use_board_tool", late).unwrap_err();
    assert_eq!(refused.code, "STALE_REVISION", "{refused}");
    let missing = bench.refused("use_board_tool", work(&board, json!({ "type": "clean_up", "nets": ["VBUS"] })));
    assert_eq!((missing.code.as_str(), &missing.details["what"]), ("NOT_FOUND", &json!("net")), "{missing}");
}

#[test]
fn t_tools_120_names_that_got_a_place_are_counted_and_the_others_are_named() {
    let bench = Bench::new();
    let board = side_by_side(&bench);
    // Both names lie on the pads of their resistors, and that of R2 has to stay there.
    let edits = json!([
        { "type": "place_text", "component": "R1", "which": "reference", "at": [10, 15] },
        { "type": "place_text", "component": "R2", "which": "reference", "at": [20, 15] },
        { "type": "place", "component": "R2", "at": [20, 15], "locked": true },
    ]);
    bench.change("edit_board", json!({ "board": board, "edits": edits }));
    let reference_of = |component: &str| {
        let texts = listed(&bench, &board, "texts")["texts"].take();
        let is_meant = |text: &&Value| text["component"] == component && text["which"] == "reference";
        texts.as_array().unwrap().iter().find(is_meant).unwrap().clone()
    };
    let reply = bench.change("use_board_tool", work(&board, json!({ "type": "place_names" })));
    assert_eq!(reply["summary"], json!(["1 name placed where it can be read"]), "{reply}");
    assert_eq!(reply["done"], json!({ "total": 1, "first": [reference_of("R1")["item"]] }));
    assert!(reference_of("R1")["at"][1].as_f64().unwrap() > 16.0, "{}", reference_of("R1"));
    let locked = reference_of("R2");
    assert_eq!(locked["at"], json!([20.0, 15.0]));
    let reason = "is locked, so its reference stays hard to read";
    let left_out = json!({ "items": [locked["item"]], "what": "R2", "reason": reason });
    assert_eq!(reply["left_out"], json!({ "total": 1, "first": [left_out] }));
    assert_eq!(bench.snapshot().undo.as_ref().unwrap().label, "Place names");

    let chosen = json!({ "type": "place_names", "components": ["R1"] });
    let again = bench.change("use_board_tool", work(&board, chosen));
    assert_eq!(
        (&again["summary"], &again["left_out"]),
        (&json!(["1 name can be read already"]), &json!([])),
        "{again}"
    );
    assert_eq!(again["revision"], reply["revision"], "nothing had to be done");
}

#[test]
fn t_tools_117_the_figures_of_a_board_are_told() {
    let bench = Bench::new();
    let board = side_by_side(&bench);
    let track = json!([{ "type": "add_track", "net": "MID", "layer": "F.Cu", "points": [[10.825, 15], [19.175, 15]] }]);
    bench.change("edit_board", json!({ "board": board, "edits": track }));
    let read = |list: &str| bench.call("get_board", json!({ "board": board, "list": list })).unwrap();
    let figures = read("figures")["figures"].take();
    assert_eq!((&figures["size"], &figures["area"]), (&json!([50.0, 30.0]), &json!(1500.0)), "{figures}");
    assert_eq!(figures["components"], json!({ "front": 2, "back": 0, "without_place": 0, "loose": 0 }));
    assert_eq!(figures["tracks"]["length"], json!(8.35));
    assert!(figures["extra_costs"]["as_of"].is_string(), "{figures}");
    assert!(figures.get("nets").is_none(), "they have a list of their own: {figures}");
    let nets = read("nets")["nets"].take();
    let mid = json!({ "net": "MID", "pads": ["R1.2", "R2.1"], "length": 8.35, "vias": 0 });
    assert_eq!(nets, json!([mid]));
}
