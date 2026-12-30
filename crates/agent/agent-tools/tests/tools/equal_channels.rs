//! T-TOOLS-121: groups that are wired in the same way are found, and the layout of one is repeated for the others.

use serde_json::{Value, json};

use crate::{
    electronics::{place, resistor},
    support::Bench,
};

/// Three dividers, the last one with a resistor more. Only the first one is finished, of the others the upper resistors
/// have their places.
fn dividers(bench: &Bench) -> Value {
    let circuit = bench.change("add_circuit", json!({ "name": "Dividers" }))["circuit"].clone();
    let resistors: Vec<_> = (1..=7).map(|number| resistor(&format!("R{number}"))).collect();
    let nets = [
        ("IN1", json!(["R1.1"])),
        ("OUT1", json!(["R1.2", "R2.1"])),
        ("IN2", json!(["R3.1"])),
        ("OUT2", json!(["R3.2", "R4.1"])),
        ("IN3", json!(["R5.1"])),
        ("OUT3", json!(["R5.2", "R6.1", "R7.1"])),
        ("GND", json!(["R2.2", "R4.2", "R6.2", "R7.2"])),
    ];
    let mut edits = vec![json!({ "type": "add_components", "components": resistors })];
    edits.extend(nets.map(|(net, pins)| json!({ "type": "connect", "net": net, "pins": pins })));
    bench.change("edit_circuit", json!({ "circuit": circuit, "edits": edits }));
    let outline = json!([{ "type": "rectangle", "from": [0, 0], "to": [50, 30] }]);
    let arguments = json!({ "name": "Dividers", "circuit": circuit, "outline": outline });
    let board = bench.change("add_board", arguments)["board"].clone();
    let edits = [
        place("R1", [10.0, 20.0]),
        place("R2", [15.0, 20.0]),
        place("R3", [10.0, 10.0]),
        place("R5", [30.0, 10.0]),
        json!({ "type": "add_track", "net": "OUT1", "layer": "F.Cu", "points": [[10.825, 20], [14.175, 20]] }),
    ];
    bench.change("edit_board", json!({ "board": board, "edits": edits }));
    board
}

#[test]
fn t_tools_121_equal_groups_are_listed_with_their_pairs() {
    let bench = Bench::new();
    let board = dividers(&bench);
    let list = |arguments: Value| {
        let mut all = json!({ "board": board, "list": "channels" });
        all.as_object_mut().unwrap().extend(arguments.as_object().unwrap().clone());
        bench.call("get_board", all)
    };
    let found = list(json!({ "components": ["R1", "r2"] })).unwrap();
    let group = json!({ "to": "R3", "pairs": [["R1", "R3"], ["R2", "R4"]], "differences": [] });
    assert_eq!((&found["main"], &found["channels"]), (&json!("R1"), &json!([group])), "{found}");
    let unlike = &found["unlike"]["first"][0];
    assert_eq!(
        (&found["unlike"]["total"], &unlike["what"], &unlike["reason"]),
        (&json!(1), &json!("R5"), &json!("has R7 on OUT3, and nothing like it is on OUT1"))
    );

    let alone = list(json!({ "components": ["R1"] })).unwrap();
    let to: Vec<_> = alone["channels"].as_array().unwrap().iter().map(|group| &group["to"]).collect();
    let beside = &alone["not_chosen"]["first"][0];
    assert_eq!((to, &alone["unlike"]), (vec![&json!("R3"), &json!("R5")], &json!([])), "{alone}");
    assert_eq!(
        (&beside["what"], &beside["reason"]),
        (&json!("R2"), &json!("has a like in every group, but was not chosen"))
    );
    let none = list(json!({})).unwrap_err();
    assert_eq!((none.code.as_str(), &none.details["field"]), ("INVALID_ARGS", &json!("components")), "{none}");
    let elsewhere = list(json!({ "list": "pads", "components": ["R1"] })).unwrap_err();
    assert_eq!(elsewhere.code, "INVALID_ARGS", "{elsewhere}");
}

#[test]
fn t_tools_121_a_repeated_layout_is_told_with_what_was_left_out() {
    let bench = Bench::new();
    let board = dividers(&bench);
    let repeat = |to: Value| {
        let tool = json!({ "type": "repeat_channel", "components": ["R1", "R2"], "to": to });
        bench.change("use_board_tool", json!({ "board": board, "tool": tool }))
    };
    let reply = repeat(json!([]));
    assert_eq!(reply["summary"], json!(["R3 is laid out like R1", "1 component was moved", "1 track was added"]));
    let first = &reply["done"]["first"];
    assert_eq!(
        (&reply["done"]["total"], &first[0]),
        (&json!(2), &json!({ "component": "R4", "at": [15.0, 10.0], "angle": 0.0 }))
    );
    let laid = bench.call("get_board", json!({ "board": board, "list": "tracks", "of": "OUT2" })).unwrap();
    let ends = [&laid["tracks"][0]["from"], &laid["tracks"][0]["to"]];
    assert_eq!((&laid["tracks"][0]["item"], ends), (&first[1], [&json!([10.825, 10.0]), &json!([14.175, 10.0])]));
    let left_out = &reply["left_out"]["first"][0];
    assert_eq!(
        (&left_out["what"], &left_out["reason"]),
        (&json!("R5"), &json!("has R7 on OUT3, and nothing like it is on OUT1"))
    );
    assert_eq!(bench.snapshot().undo.as_ref().unwrap().label, "Repeat layout");

    let again = repeat(json!(["R3"]));
    assert_eq!((&again["summary"], &again["left_out"]), (&json!(["R3 is laid out like R1 already"]), &json!([])));
    assert_eq!(again["revision"], reply["revision"], "nothing had to be done");
}
