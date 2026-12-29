//! T-TOOLS-79: agents read and set how thick the copper of a board is, and learn what the user has to order.

use serde_json::{Value, json};

use crate::{
    electronics::{TwoResistors, two_resistors},
    support::Bench,
};

struct Desk {
    bench: Bench,
    board: Value,
}

impl Desk {
    fn new() -> Self {
        let bench = Bench::new();
        let TwoResistors { board, .. } = two_resistors(&bench);
        Self { bench, board }
    }

    fn edit(&self, edits: Value) {
        self.bench.change("edit_board", json!({ "board": self.board, "edits": edits }));
    }

    /// The layers, the thickness, and the copper outside and inside.
    fn read(&self) -> [Option<Value>; 4] {
        let board = self.bench.call("get_board", json!({ "board": self.board })).unwrap();
        ["copper_layers", "thickness", "outer_copper", "inner_copper"].map(|name| board.get(name).cloned())
    }

    /// Without its path and the components without an order number.
    fn exported(&self, format: &str) -> Value {
        let path = if format == "jlcpcb" { "order" } else { "order.zip" };
        let item = json!({ "type": "board", "id": self.board });
        let arguments =
            json!({ "item": item, "format": format, "path": path, "overwrite": true, "despite_problems": true });
        let mut reply = self.bench.call("export_file", arguments).unwrap();
        reply.as_object_mut().unwrap().retain(|name, _| !["path", "without_number"].contains(&name.as_str()));
        reply
    }
}

#[test]
fn t_tools_79_a_board_says_how_thick_its_copper_is_and_keeps_what_is_left_out() {
    let desk = Desk::new();
    let some = |value: f64| Some(json!(value));
    assert_eq!(desk.read(), [Some(json!(2)), some(1.6), some(0.035), None], "no inner layers, no inner copper");
    desk.edit(json!([{ "type": "set_layers", "copper_layers": 4 }]));
    assert_eq!(desk.read(), [Some(json!(4)), some(1.6), some(0.035), some(0.0175)]);
    desk.edit(json!([{ "type": "set_layers", "outer_copper": 0.07 }]));
    assert_eq!(desk.read(), [Some(json!(4)), some(1.6), some(0.07), some(0.0175)]);
    desk.edit(json!([{ "type": "set_layers", "inner_copper": 0.035, "thickness": 2 }]));
    assert_eq!(desk.read(), [Some(json!(4)), some(2.0), some(0.07), some(0.035)]);

    for (edit, expected) in [
        (json!({ "outer_copper": 35 }), "edits[0].outer_copper: must be above 0 and at most 1 mm"),
        (json!({ "inner_copper": 0 }), "edits[0].inner_copper: must be above 0 and at most 1 mm"),
        (json!({ "thickness": 0.21 }), "edits[0].thickness: the board has to be thicker than the 0.21 mm of all"),
    ] {
        let mut edit = edit;
        edit["type"] = json!("set_layers");
        let refused = desk.bench.refused("edit_board", json!({ "board": desk.board, "edits": [edit] }));
        assert_eq!(refused.code, "INVALID_ARGS");
        assert!(refused.message.contains(expected), "{}", refused.message);
    }
}

#[test]
fn t_tools_79_an_export_names_the_copper_to_order() {
    let desk = Desk::new();
    assert_eq!(desk.exported("fabrication"), json!({ "outer_copper": 0.035 }));
    assert_eq!(desk.exported("jlcpcb"), json!({ "outer_copper": 0.035, "ounces": { "outer": 1.0 } }));
    desk.edit(json!([{ "type": "set_layers", "copper_layers": 4, "outer_copper": 0.07 }]));
    assert_eq!(desk.exported("fabrication"), json!({ "outer_copper": 0.07, "inner_copper": 0.0175 }));
    let ounces = json!({ "outer": 2.0, "inner": 0.5 });
    let expected = json!({ "outer_copper": 0.07, "inner_copper": 0.0175, "ounces": ounces });
    assert_eq!(desk.exported("jlcpcb"), expected);
    desk.edit(json!([{ "type": "set_layers", "inner_copper": 0.105 }]));
    assert_eq!(desk.exported("jlcpcb")["ounces"], json!({ "outer": 2.0, "inner": null }), "nothing is as thick");
}

#[test]
fn t_tools_79_an_export_for_jlcpcb_names_the_worst_of_what_is_too_fine() {
    let desk = Desk::new();
    let track = json!({
        "type": "add_track", "net": "MID", "layer": "F.Cu", "width": 0.08, "points": [[30, 2], [40, 2], [40, 4]],
    });
    let mut edits = vec![json!({ "type": "set_minimums", "track_width": 0.05 }), track];
    edits.extend((0..20).map(|y| {
        let shape = json!({ "type": "lines", "points": [[10, 5 + y], [20, 5 + y]] });
        json!({ "type": "add_drawing", "layer": "F.Cu", "width": 0.09, "shape": shape })
    }));
    desk.edit(json!(edits));
    let reply = desk.exported("jlcpcb");
    let (too_fine, first) = (&reply["too_fine"], reply["too_fine"]["first"].as_array().unwrap());
    assert_eq!((&too_fine["total"], first.len()), (&json!(21), 20));
    let text = "the track of MID is 0.08 mm wide, but at least 0.1 mm are needed";
    assert_eq!((&first[0]["text"], &first[0]["severity"]), (&json!(text), &json!("warning")));
    assert_eq!((&first[0]["at"], &first[0]["layer"]), (&json!([35.0, 2.0]), &json!("F.Cu")));
    assert_eq!(desk.exported("fabrication").get("too_fine"), None);
}
