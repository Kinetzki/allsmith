//! T-TOOLS-116: a case around a board, with the values that suit it and with own ones.

use serde_json::{Value, json};

use crate::{
    electronics::{TwoResistors, place, two_resistors},
    support::{Bench, part_ref},
};

/// 50 × 30 mm with a hole for an M3 screw in each corner. R1 is in the middle and R2 at the right edge.
fn board_with_holes(bench: &Bench) -> Value {
    let TwoResistors { board, .. } = two_resistors(bench);
    let hole = |[x, y]: [f64; 2]| json!({ "type": "circle", "center": [x, y], "radius": 1.6 });
    let mut shapes = vec![json!({ "type": "rectangle", "from": [0, 0], "to": [50, 30] })];
    shapes.extend([[4.0, 4.0], [46.0, 4.0], [46.0, 26.0], [4.0, 26.0]].map(hole));
    let edits = json!([
        { "type": "set_outline", "shapes": shapes },
        place("R1", [25.0, 15.0]),
        place("R2", [49.0, 15.0]),
    ]);
    bench.change("edit_board", json!({ "board": board, "edits": edits }));
    board
}

fn case(board: &Value, choices: Value) -> Value {
    json!({ "what": { "type": "case", "board": board, "choices": choices } })
}

#[test]
fn t_tools_116_a_case_comes_with_its_lid_an_assembly_and_what_it_takes() {
    let bench = Bench::new();
    let board = board_with_holes(&bench);
    let made = bench.change("make_part", json!({ "what": { "type": "case", "board": board } }));
    assert_eq!((&made["name"], &made["is_new"]), (&json!("Divider case"), &json!(true)));
    let changed = made["changed"].as_array().unwrap();
    assert!(changed.contains(&part_ref(&made["part"])) && changed.contains(&part_ref(&made["lid"])), "{made}");
    assert_eq!(made["problems"], json!([]));

    let plan = &made["plan"];
    assert_eq!((&plan["screws"], &plan["sizes"]["wall"]), (&json!(true), &json!(2.0)));
    let (screw, insert) = (&plan["parts"][0], &plan["parts"][1]);
    assert_eq!((&screw["kind"], &screw["size"], &screw["count"]), (&json!("cap_screw"), &json!("M3"), &json!(4)));
    assert_eq!(insert, &json!({ "kind": "insert", "size": "M3", "length": null, "count": 4 }));
    assert_eq!(plan["openings"], json!([{ "component": "R2", "is_open": false }]));
    assert_eq!(plan["not_done"], json!([]));

    let screw = json!({ "what": { "type": "standard", "kind": screw["kind"], "size": screw["size"], "length": screw["length"] } });
    assert_eq!(bench.change("make_part", screw)["is_new"], json!(true));

    let assembly = json!({ "item": { "type": "assembly", "id": made["assembly"] } });
    let assembly = bench.call("get_model", assembly).unwrap();
    assert_eq!(assembly["name"], "Divider in its case");
    let instances = assembly["instances"].as_array().unwrap();
    let names: Vec<_> = instances.iter().map(|instance| instance["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["Case", "Divider", "Lid"]);

    let thicker = json!({ "edits": [{ "type": "set", "name": "case_wall", "formula": "3" }] });
    assert_eq!(bench.change("edit_numbers", thicker)["problems"], json!([]));
}

#[test]
fn t_tools_116_own_values_take_the_place_of_the_suggested_ones() {
    let bench = Bench::new();
    let board = board_with_holes(&bench);
    let choices = json!({ "wall": 3, "corner": 0, "screws": false, "openings": ["R2"] });
    let plan = bench.change("make_part", case(&board, choices))["plan"].take();
    let sizes = &plan["sizes"];
    assert_eq!((&sizes["wall"], &sizes["corner"], &sizes["floor"]), (&json!(3.0), &json!(0.0), &json!(2.0)));
    assert_eq!((&plan["screws"], &plan["parts"]), (&json!(false), &json!([])));
    assert_eq!(plan["not_done"], json!([]), "nobody has to be told what was asked for");
    assert_eq!(plan["openings"], json!([{ "component": "R2", "is_open": true }]));
}

#[test]
fn t_tools_116_a_case_that_does_not_fit_is_refused_with_the_reason() {
    let bench = Bench::new();
    let board = board_with_holes(&bench);
    let before = bench.state();
    for (choices, expected) in [
        (json!({ "above": 0.2 }), "above "),
        (json!({ "openings": ["J9"] }), "openings cannot be made for J9, which does not stand on the board"),
        (json!({ "walls": 3 }), "unknown field `walls`"),
    ] {
        let error = bench.refused("make_part", case(&board, choices));
        assert_eq!(error.code, "INVALID_ARGS");
        assert!(error.message.contains(expected), "{}", error.message);
    }
    let nowhere = json!("00000000-0000-4000-8000-000000000000");
    assert_eq!(bench.refused("make_part", case(&nowhere, json!({}))).code, "NOT_FOUND");
    assert_eq!(bench.state(), before);
}
