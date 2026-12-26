//! Moving and changing what lies on a board already.

use serde_json::{Value, json};

use crate::{
    electronics::{TwoResistors, place, two_resistors},
    support::Bench,
};

/// R1 and R2 at 10 and 20 mm, with a track between them.
struct Laid {
    bench: Bench,
    board: Value,
}

impl Laid {
    fn new() -> Self {
        let bench = Bench::new();
        let TwoResistors { circuit, board } = two_resistors(&bench);
        let edits = json!([{ "type": "connect", "net": "GND", "pins": ["R1.1", "R2.2"] }]);
        bench.change("edit_circuit", json!({ "circuit": circuit, "edits": edits }));
        let laid = Self { bench, board };
        let track =
            json!({ "type": "add_track", "net": "MID", "layer": "F.Cu", "points": [[10.825, 15], [19.175, 15]] });
        laid.edit(json!([place("R1", [10.0, 15.0]), place("R2", [20.0, 15.0]), track]));
        laid
    }

    fn edit(&self, edits: Value) -> Value {
        self.bench.change("edit_board", json!({ "board": self.board, "edits": edits }))
    }

    /// Adds one thing and names it.
    fn add(&self, edit: Value) -> Value {
        self.edit(json!([edit]))["created"]["first"][0].clone()
    }

    fn refused(&self, edits: Value) -> (String, String) {
        let refused = self.bench.refused("edit_board", json!({ "board": self.board, "edits": edits }));
        (refused.code, refused.message)
    }

    fn list(&self, list: &str) -> Vec<Value> {
        let mut shown = self.bench.call("get_board", json!({ "board": self.board, "list": list })).unwrap();
        serde_json::from_value(shown[list].take()).unwrap()
    }

    fn show(&self, list: &str, item: &Value) -> Value {
        self.list(list).into_iter().find(|shown| shown["item"] == *item).unwrap()
    }

    fn at(&self, reference: &str) -> Value {
        let shown = self.list("components").into_iter().find(|shown| shown["reference"] == reference).unwrap();
        json!([shown["at"], shown["angle"], shown["side"]])
    }
}

/// With some of its fields replaced.
fn with(mut shown: Value, changed: Value) -> Value {
    shown.as_object_mut().unwrap().extend(changed.as_object().unwrap().clone());
    shown
}

#[test]
fn t_tools_31_components_and_copper_are_moved_turned_and_flipped_as_one() {
    let laid = Laid::new();
    let track = laid.list("tracks")[0]["item"].clone();
    let text = laid.add(json!({ "type": "add_text", "text": "x", "at": [15, 20] }));
    let items = json!(["r1", "R2", "R1", track, text]);
    let before = laid.bench.snapshot().project.clone();
    let by = laid.edit(json!([{ "type": "move", "items": items, "by": [5, -2] }]));
    assert_eq!((&by["open_connections"], by.get("created")), (&json!(1), None), "GND is open still: {by}");
    assert_eq!(laid.at("R1"), json!([[15.0, 13.0], 0.0, "front"]));
    let shown = laid.show("tracks", &track);
    assert_eq!((&shown["from"], &shown["to"]), (&json!([15.825, 13.0]), &json!([24.175, 13.0])));
    assert_eq!(laid.show("texts", &text)["at"], json!([20.0, 18.0]));

    laid.edit(json!([{ "type": "move", "items": items, "turn": 90, "flip": true, "around": [20, 13] }]));
    assert_eq!(laid.at("R1"), json!([[20.0, 8.0], 90.0, "back"]));
    let shown = laid.show("tracks", &track);
    assert_eq!((&shown["from"], &shown["layer"]), (&json!([20.0, 8.825]), &json!("B.Cu")));
    laid.bench.change("undo", json!({}));
    laid.bench.change("undo", json!({}));
    assert_eq!(laid.bench.snapshot().project, before);
}

#[test]
fn t_tools_31_a_move_builds_on_the_edits_before_it_and_a_refusal_names_the_edit() {
    let laid = Laid::new();
    let track = laid.list("tracks")[0]["item"].clone();
    let hole = json!({ "type": "add_footprint", "footprint": "Resistor_SMD:R_0603_1608Metric", "reference": "H1",
        "at": [40, 25] });
    let together = json!([
        hole,
        { "type": "delete", "items": [track] },
        place("R1", [12.0, 20.0]),
        { "type": "move", "items": ["R1", "H1"], "by": [0, 1] },
    ]);
    let done = laid.edit(together);
    assert_eq!(done["created"]["total"], 1, "a hole that is made and then moved: {done}");
    assert_eq!(laid.at("R1"), json!([[12.0, 21.0], 0.0, "front"]));
    assert_eq!(laid.at("H1"), json!([[40.0, 26.0], 0.0, "front"]));

    let laid = Laid::new();
    let track = laid.list("tracks")[0]["item"].clone();
    let edits = json!([place("R1", [10.0, 15.0]), { "type": "move", "items": [track], "by": [-1.65, 0] }]);
    let refused = laid.bench.refused("edit_board", json!({ "board": laid.board, "edits": edits }));
    assert_eq!(refused.code, "RULE_BROKEN", "{refused}");
    assert_eq!(refused.details["problems"][0]["edit"], 1, "{}", refused.details);
}

#[test]
fn t_tools_31_what_cannot_be_moved_is_refused_with_what_to_do() {
    let laid = Laid::new();
    let caption = laid.list("texts")[0]["item"].clone();
    let owner = caption.as_str().unwrap().split_once(':').unwrap().1.to_owned();
    let text = laid.add(json!({ "type": "add_text", "text": "x", "at": [40, 5] }));
    let unknown = "track:00000000-0000-0000-0000-00000000dead";
    for (edit, code, words) in [
        (json!({ "items": [], "by": [1, 0] }), "INVALID_ARGS", "edits[0]: items"),
        (json!({ "items": ["R1"] }), "INVALID_ARGS", "`by`"),
        (json!({ "items": ["R1"], "turn": 90 }), "INVALID_ARGS", "around"),
        (json!({ "items": ["R1"], "flip": true }), "INVALID_ARGS", "around"),
        (json!({ "items": [format!("pad:{owner}:0")], "by": [1, 0] }), "INVALID_ARGS", "footprint"),
        (json!({ "items": [text, caption], "by": [1, 0] }), "INVALID_ARGS", "place_text"),
        (json!({ "items": ["R9"], "by": [1, 0] }), "NOT_FOUND", "R9"),
        (json!({ "items": [unknown], "by": [1, 0] }), "NOT_FOUND", unknown),
    ] {
        let mut edit = edit;
        edit["type"] = json!("move");
        let (refused, message) = laid.refused(json!([edit]));
        assert!(refused == code && message.contains(words), "{edit}: {refused} {message}");
    }
    laid.edit(json!([{ "type": "take_off", "components": ["R1"] }]));
    let (code, message) = laid.refused(json!([{ "type": "move", "items": ["R1"], "by": [1, 0] }]));
    assert!(code == "INVALID_ARGS" && message.contains("Place it first"), "{message}");
    laid.edit(json!([{ "type": "place", "component": "R1", "at": [10, 15], "locked": true }]));
    assert_eq!(laid.refused(json!([{ "type": "move", "items": ["R1"], "by": [1, 0] }])).0, "LOCKED");
}

#[test]
fn t_tools_32_only_what_is_named_changes_and_the_item_keeps_its_name() {
    let laid = Laid::new();
    let square = json!([[30, 5], [40, 5], [40, 15], [30, 15]]);
    let smaller = json!([[31.0, 5.0], [40.0, 5.0], [40.0, 15.0]]);
    let line = json!({ "type": "lines", "points": [[30, 20], [35, 20]] });
    let circle = json!({ "type": "circle", "center": [30.0, 20.0], "radius": 2.0 });
    let cases = [
        (
            "tracks",
            json!({ "type": "add_track", "net": "MID", "layer": "F.Cu", "points": [[5, 5], [8, 5]] }),
            vec![json!({ "width": 0.4 }), json!({ "layer": "B.Cu", "net": "GND" })],
        ),
        (
            "vias",
            json!({ "type": "add_via", "net": "MID", "at": [25, 25] }),
            vec![json!({ "diameter": 0.9, "hole": 0.5 }), json!({ "net": "GND", "rings": "joined" })],
        ),
        (
            "areas",
            json!({ "type": "add_area", "net": "GND", "layers": ["B.Cu"], "outline": square, "name": "Ground" }),
            vec![
                json!({ "outline": smaller, "priority": 3 }),
                json!({ "clearance": 0.3, "min_width": 0.2, "pads": "solid", "islands": "keep" }),
                json!({ "net": "MID", "layers": ["F.Cu"], "name": "Middle" }),
            ],
        ),
        (
            "keepouts",
            json!({ "type": "add_keepout", "layers": ["B.Cu"], "outline": square, "forbids": { "tracks": true } }),
            vec![json!({ "outline": smaller }), json!({ "name": "Antenna", "layers": ["F.Cu"] })],
        ),
        (
            "texts",
            json!({ "type": "add_text", "text": "V1", "at": [40, 25] }),
            vec![
                json!({ "text": "V2" }),
                json!({ "at": [41.0, 24.0], "angle": 90.0, "layer": "B.SilkS" }),
                json!({ "size": 2.0, "pen": 0.3, "horizontal": "left", "vertical": "top" }),
            ],
        ),
        (
            "drawings",
            json!({ "type": "add_drawing", "layer": "F.SilkS", "shape": line }),
            vec![json!({ "shape": circle, "filled": true }), json!({ "layer": "Dwgs.User", "width": 0.2 })],
        ),
    ];
    for (kind, add, changes) in cases {
        let item = laid.add(add);
        let list = if kind == "keepouts" { "areas" } else { kind };
        for change in changes {
            let before = laid.show(list, &item);
            let edit = with(json!({ "type": format!("change_{kind}"), "items": [item, item] }), change.clone());
            let done = laid.edit(json!([edit]));
            assert!(done.get("created").is_none(), "{done}");
            let mut expected = with(before, change);
            let mut shown = laid.show(list, &item);
            // What an area covers follows from its outline.
            for shown in [&mut expected, &mut shown] {
                shown.as_object_mut().unwrap().remove("filled");
            }
            assert_eq!(shown, expected, "{kind}");
        }
    }
    let changed = json!({ "type": "change_keepouts", "items": [laid.list("areas")[1]["item"]],
        "forbids": { "vias": true } });
    laid.edit(json!([changed]));
    let forbids = &laid.list("areas")[1]["forbids"];
    assert_eq!((&forbids["tracks"], &forbids["vias"]), (&json!(false), &json!(true)));
}

#[test]
fn t_tools_32_several_are_changed_at_once_unless_one_breaks_a_rule() {
    let laid = Laid::new();
    let added = laid.edit(json!([
        { "type": "add_track", "net": "MID", "layer": "B.Cu", "points": [[5, 5], [8, 5], [8, 8]] },
    ]))["created"]["first"]
        .clone();
    laid.edit(json!([{ "type": "change_tracks", "items": added, "width": 0.5 }]));
    let widths: Vec<_> = laid.list("tracks").iter().map(|track| track["width"].clone()).collect();
    assert_eq!(widths, [json!(0.2), json!(0.5), json!(0.5)]);

    let between = laid.list("tracks")[0]["item"].clone();
    let ground = json!({ "type": "change_tracks", "items": [between], "net": "GND" });
    let edits = json!([{ "type": "change_tracks", "items": added, "width": 0.4 }, ground]);
    let refused = laid.bench.refused("edit_board", json!({ "board": laid.board, "edits": edits }));
    assert_eq!(refused.code, "RULE_BROKEN", "it would join two nets: {refused}");
    assert_eq!(refused.details["problems"][0]["edit"], 1, "{}", refused.details);
}

#[test]
fn t_tools_32_an_item_of_another_kind_or_one_that_is_not_there_is_refused() {
    let laid = Laid::new();
    let track = laid.list("tracks")[0]["item"].clone();
    let outline = json!([[30, 5], [40, 5], [40, 15]]);
    let area = laid.add(json!({ "type": "add_area", "net": "GND", "layers": ["B.Cu"], "outline": outline }));
    let caption = laid.list("texts")[0]["item"].clone();
    for (kind, items, change, code, words) in [
        ("vias", json!([track]), json!({ "hole": 0.3 }), "INVALID_ARGS", "is no via"),
        ("tracks", json!([track, area]), json!({ "width": 0.3 }), "INVALID_ARGS", "is no track"),
        ("keepouts", json!([area]), json!({ "name": "x" }), "INVALID_ARGS", "is no keep-out"),
        ("texts", json!([caption]), json!({ "text": "x" }), "INVALID_ARGS", "is no text of its own"),
        ("tracks", json!(["R1"]), json!({ "width": 0.3 }), "INVALID_ARGS", "R1"),
        ("tracks", json!([]), json!({ "width": 0.3 }), "INVALID_ARGS", "at least one"),
        ("tracks", json!(["track:00000000-0000-0000-0000-00000000dead"]), json!({}), "NOT_FOUND", "dead"),
        ("tracks", json!([track]), json!({ "net": "GDN" }), "NOT_FOUND", "GDN"),
        ("tracks", json!([track]), json!({ "layer": "In3.Cu" }), "INVALID_ARGS", "edits[0]"),
        ("tracks", json!([track]), json!({ "width": 0 }), "INVALID_ARGS", "edits[0]"),
        ("areas", json!([area]), json!({ "outline": [[0, 0], [1, 1]] }), "INVALID_ARGS", "edits[0]"),
    ] {
        let edit = with(json!({ "type": format!("change_{kind}"), "items": items }), change);
        let (refused, message) = laid.refused(json!([edit]));
        assert!(refused == code && message.contains(words), "{edit}: {refused} {message}");
    }
}
