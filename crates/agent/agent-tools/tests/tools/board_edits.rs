//! Every kind of edit that an agent can make on a board.

use allsmith_electronics_model::ViaRings;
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

    fn edit(&self, edits: Value) -> Value {
        self.bench.change("edit_board", json!({ "board": self.board, "edits": edits }))
    }

    fn read(&self, list: &str) -> Value {
        self.bench.call("get_board", json!({ "board": self.board, "list": list })).unwrap()
    }

    fn items(&self, list: &str) -> Vec<Value> {
        self.read(list)[list].as_array().unwrap().clone()
    }

    fn rules(&self) -> Value {
        self.read("outline")["rules"].clone()
    }
}

/// The object without these fields.
fn without(value: &Value, fields: &[&str]) -> Value {
    let mut value = value.clone();
    value.as_object_mut().unwrap().retain(|name, _| !fields.contains(&name.as_str()));
    value
}

#[test]
fn t_tools_08_rules_change_only_where_an_edit_names_them() {
    let desk = Desk::new();
    let before = desk.rules();
    desk.edit(json!([
        { "type": "set_layers", "thickness": 1.2 },
        { "type": "set_layers", "copper_layers": 4 },
        { "type": "set_minimums", "hole": 0.2 },
        { "type": "set_minimums", "spokes": 1 },
        { "type": "set_openings", "mask_margin": 0.05 },
        { "type": "set_openings", "covers_vias": [true, false] },
    ]));
    let board = desk.read("outline");
    assert_eq!((&board["copper_layers"], &board["thickness"]), (&json!(4), &json!(1.2)));
    let (minimum, changed) = (&board["rules"]["minimum"], ["hole", "spokes"]);
    assert_eq!((&minimum["hole"], &minimum["spokes"]), (&json!(0.2), &json!(1)));
    assert_eq!(without(minimum, &changed), without(&before["minimum"], &changed));
    let openings =
        json!({ "mask_margin": 0.05, "paste_margin": 0.0, "paste_ratio": 0.0, "covers_vias": [true, false] });
    assert_eq!(board["openings"], openings);
}

#[test]
fn t_tools_08_net_classes_are_made_changed_and_deleted() {
    let desk = Desk::new();
    let track = json!({ "type": "add_track", "net": "MID", "layer": "B.Cu", "points": [[5, 5], [10, 5]] });
    desk.edit(json!([{ "type": "set_class", "name": "Power", "track_width": 0.5, "nets": ["MID"] }, track]));
    assert_eq!(desk.items("tracks")[0]["width"], 0.5, "the edits before count");
    assert_eq!(desk.items("nets")[0]["class"], "Power");

    desk.edit(json!([
        { "type": "set_class", "name": "Power", "clearance": 0.3 },
        { "type": "set_class", "name": "Default", "track_width": 0.25 },
    ]));
    let rules = desk.rules();
    let power = json!({ "clearance": 0.3, "track_width": 0.5, "via_diameter": 0.6, "via_hole": 0.3 });
    assert_eq!(rules["classes"], json!([{ "name": "Power", "class": power }]));
    assert_eq!((&rules["default"]["track_width"], &rules["default"]["clearance"]), (&json!(0.25), &json!(0.2)));
    assert_eq!(desk.items("nets")[0]["class"], "Power", "it keeps its nets");

    desk.edit(json!([{ "type": "set_class", "name": "Signals", "nets": ["MID"] }]));
    assert_eq!(desk.items("nets")[0]["class"], "Signals", "a net is in one class");
    assert_eq!(desk.rules()["classes"][1]["class"]["track_width"], 0.25, "a new class starts like Default");
    desk.edit(json!([{ "type": "delete_class", "name": "Signals" }, { "type": "delete_class", "name": "Power" }]));
    assert_eq!(desk.rules()["classes"], json!([]));
    assert!(desk.items("nets")[0].get("class").is_none());
}

#[test]
fn t_tools_08_footprints_without_a_component_are_added_moved_and_deleted() {
    let desk = Desk::new();
    let name = "Resistor_SMD:R_0603_1608Metric";
    let made = desk.edit(json!([
        { "type": "add_footprint", "footprint": name, "reference": "H1", "at": [5, 5], "nets": { "1": "MID" } },
        { "type": "add_footprint", "footprint": name, "at": [40, 5], "angle": 90, "side": "back" },
        { "type": "place", "component": "h1", "at": [5, 25], "locked": true },
    ]));
    let created = made["created"]["first"].as_array().unwrap();
    assert_eq!((&made["created"]["total"], created.len()), (&json!(2), 2), "moving creates nothing");
    let loose = |place: usize| {
        let items = desk.items("components");
        items.into_iter().find(|item| item["item"] == created[place]).unwrap()
    };
    let (first, second) = (loose(0), loose(1));
    assert_eq!(
        (&first["reference"], &first["at"], &first["locked"]),
        (&json!("H1"), &json!([5.0, 25.0]), &json!(true))
    );
    assert_eq!((&second["angle"], &second["side"], &second["footprint"]), (&json!(90.0), &json!("back"), &json!(name)));
    let pads = desk.items("pads");
    assert_eq!(pads.iter().find(|pad| pad["pad"] == "H1.1").unwrap()["net"], "MID");
    let copies = &desk.bench.snapshot().project.footprints;
    assert_eq!(copies.len(), 1, "the project has one copy for the components and for these");

    desk.edit(json!([{ "type": "place", "component": created[1], "at": [30, 5] }]));
    assert_eq!((&loose(1)["at"], &loose(1)["angle"]), (&json!([30.0, 5.0]), &json!(90.0)));
    let locked = json!({ "board": desk.board, "edits": [{ "type": "delete", "items": [created[0]] }] });
    assert_eq!(desk.bench.refused("edit_board", locked).code, "LOCKED");
    desk.edit(json!([{ "type": "delete", "items": [created[1]] }]));
    assert_eq!(desk.read("components")["total"], 3);
}

#[test]
fn t_tools_08_components_get_a_place_and_lose_it_again() {
    let desk = Desk::new();
    let place = |reference: &str, x: i32| json!({ "type": "place", "component": reference, "at": [x, 15] });
    let placed = |desk: &Desk| {
        let items = desk.items("components");
        [items[0]["placed"] == true, items[1]["placed"] == true]
    };
    desk.edit(json!([place("R1", 10), place("R2", 20)]));
    assert_eq!(placed(&desk), [true, true]);
    desk.edit(json!([{ "type": "take_off", "components": ["r2"] }]));
    assert_eq!(placed(&desk), [true, false]);
}

#[test]
fn t_tools_08_an_area_fills_the_board_and_makes_way() {
    let desk = Desk::new();
    let place = |reference: &str, x: i32| json!({ "type": "place", "component": reference, "at": [x, 15] });
    let area = json!({ "type": "add_area", "net": "MID", "layers": ["F.Cu", "B.Cu"], "islands": "keep" });
    let made = desk.edit(json!([place("R1", 10), place("R2", 20), area]));
    assert_eq!(made["open_connections"], 0, "the area joins both pads");
    let shown = desk.items("areas")[0].clone();
    assert_eq!(shown["item"], made["created"]["first"][0]);
    assert_eq!(shown["outline"], json!([[0.0, 0.0], [50.0, 0.0], [50.0, 30.0], [0.0, 30.0]]));
    assert_eq!(
        (&shown["net"], &shown["layers"], &shown["pads"]),
        (&json!("MID"), &json!(["F.Cu", "B.Cu"]), &json!("spokes"))
    );
    // The edge keeps 0.5 mm.
    let (front, back) = (shown["filled"]["F.Cu"].as_f64().unwrap(), shown["filled"]["B.Cu"].as_f64().unwrap());
    assert!((back - 49.0 * 29.0).abs() < 1.0 && front < back - 2.0, "{front} {back}");

    let keepout = json!({
        "type": "add_keepout", "layers": ["*.Cu"], "outline": [[30, 0], [50, 0], [50, 30], [30, 30]],
        "forbids": { "areas": true, "vias": true },
    });
    desk.edit(json!([keepout]));
    let areas = desk.items("areas");
    assert_eq!(areas[1]["forbids"]["vias"], true);
    let back = areas[0]["filled"]["B.Cu"].as_f64().unwrap();
    assert!((back - 29.5 * 29.0).abs() < 1.0, "{back}");
}

#[test]
fn t_tools_08_texts_and_drawings_are_shown_in_the_words_that_made_them() {
    let desk = Desk::new();
    let text = json!({
        "text": "+3V3", "at": [5.0, 5.0], "angle": 90.0, "layer": "B.SilkS", "size": 2.0, "pen": 0.3,
        "horizontal": "left", "vertical": "center",
    });
    let shape = json!({ "type": "circle", "center": [10.0, 10.0], "radius": 2.0 });
    let drawing = json!({ "layer": "F.Cu", "shape": shape, "width": 0.25, "filled": true, "net": "MID" });
    let edit = |kind: &str, value: &Value| {
        let mut edit = value.clone();
        edit["type"] = json!(kind);
        edit
    };
    let short = json!({ "type": "add_text", "text": "Rev A", "at": [25, 2] });
    let made = desk.edit(json!([edit("add_text", &text), edit("add_drawing", &drawing), short]));
    assert!(desk.items("texts").iter().all(|text| text.get("which").is_none()), "no component has a place yet");
    let (texts, drawings) = (desk.items("texts"), desk.items("drawings"));
    assert_eq!((without(&texts[0], &["item"]), without(&drawings[0], &["item"])), (text, drawing));
    assert_eq!(
        (&texts[1]["layer"], &texts[1]["size"], &texts[1]["pen"]),
        (&json!("F.SilkS"), &json!(1.0), &json!(0.15))
    );
    let items = json!([texts[0]["item"], drawings[0]["item"], texts[1]["item"]]);
    assert_eq!(made["created"], json!({ "total": 3, "first": items }));
    desk.edit(json!([{ "type": "delete", "items": items }]));
    assert_eq!((desk.items("texts").len(), desk.items("drawings").len()), (0, 0));
}

#[test]
fn t_tools_08_tracks_and_vias_are_deleted_by_the_names_in_the_lists() {
    let desk = Desk::new();
    let track = json!({ "type": "add_track", "net": "MID", "layer": "F.Cu", "points": [[5, 5], [10, 5], [10, 10]] });
    let made = desk.edit(json!([track, { "type": "add_via", "net": "MID", "at": [10, 10] }]));
    let names = |list: &str| desk.items(list).iter().map(|item| item["item"].clone()).collect::<Vec<_>>();
    let all = [names("tracks"), names("vias")].concat();
    assert_eq!(made["created"], json!({ "total": 3, "first": all }));
    desk.edit(json!([{ "type": "delete", "items": [all[0], all[2]] }]));
    assert_eq!((names("tracks"), names("vias")), (vec![all[1].clone()], vec![]));
}

#[test]
fn t_tools_16_an_agent_chooses_the_rings_of_a_via() {
    let desk = Desk::new();
    desk.edit(json!([
        { "type": "set_layers", "copper_layers": 4 },
        { "type": "add_via", "net": "MID", "at": [5, 5] },
        { "type": "add_via", "net": "MID", "at": [10, 10], "rings": "joined_and_ends" },
        { "type": "add_track", "net": "MID", "layer": "In1.Cu", "points": [[10, 10], [15, 10]] },
    ]));
    let rings: Vec<_> = desk.items("vias").iter().map(|via| via["rings"].clone()).collect();
    assert_eq!(rings, ["all", "joined_and_ends"]);
    let vias = &desk.bench.snapshot().project.boards[0].vias;
    assert_eq!([vias[0].rings, vias[1].rings], [ViaRings::All, ViaRings::JoinedAndEnds]);
    let edits = json!([{ "type": "add_via", "net": "MID", "at": [20, 10], "rings": "none" }]);
    let error = desk.bench.refused("edit_board", json!({ "board": desk.board, "edits": edits }));
    assert_eq!(error.code, "INVALID_ARGS", "{error}");
}

#[test]
fn t_tools_16_an_agent_sees_and_places_the_texts_of_a_component() {
    let desk = Desk::new();
    let texts = |of: &Value| {
        let arguments = json!({ "board": desk.board, "list": "texts", "of": of });
        desk.bench.call("get_board", arguments).unwrap()["texts"].as_array().unwrap().clone()
    };
    let hole = json!({ "type": "add_footprint", "footprint": "Resistor_SMD:R_0603_1608Metric", "at": [40, 5] });
    let place = json!({ "type": "place", "component": "R1", "at": [10, 15], "angle": 90 });
    let hole = desk.edit(json!([place, hole]))["created"]["first"][0].clone();
    let before = texts(&json!("r1"));
    assert_eq!(before.len(), 2);
    assert_eq!((&before[0]["which"], &before[1]["which"]), (&json!("reference"), &json!("value")));
    assert_eq!((&before[0]["component"], &before[0]["text"]), (&json!("R1"), &json!("R1")));
    assert_eq!(texts(&Value::Null).len(), 4, "R2 has no place yet");

    let put = |component: &Value, which: &str, at: [f64; 2]| json!({ "type": "place_text", "component": component, "which": which, "at": at });
    let hide = json!({ "type": "place_text", "component": "R1", "which": "value", "hidden": true });
    let made = desk.edit(json!([put(&json!("R1"), "reference", [12.5, 18.0]), put(&hole, "value", [42.0, 7.0]), hide]));
    assert!(made.get("created").is_none(), "moving creates nothing: {made}");
    let after = texts(&json!("R1"));
    assert_eq!((&after[0]["at"], &after[0]["angle"]), (&json!([12.5, 18.0]), &before[0]["angle"]));
    assert_eq!((&after[1]["at"], &after[1]["hidden"]), (&before[1]["at"], &json!(true)));
    let all = texts(&Value::Null);
    let of_hole: Vec<_> = all.iter().filter(|text| text["component"] == hole).collect();
    assert_eq!((of_hole.len(), &of_hole[1]["at"]), (2, &json!([42.0, 7.0])));

    let turned = json!({ "type": "place_text", "component": "R1", "which": "reference", "angle": 0 });
    desk.edit(json!([turned, { "type": "place", "component": "R1", "at": [20, 15] }]));
    let along = &texts(&json!("R1"))[0];
    assert_eq!((&along["at"], &along["angle"]), (&json!([22.5, 18.0]), &json!(0.0)), "it goes along");
    let reset = |which: &str| json!({ "type": "place_text", "component": "R1", "which": which, "reset": true });
    desk.edit(json!([reset("reference"), reset("value"), { "type": "place", "component": "R1", "at": [10, 15] }]));
    assert_eq!(texts(&json!("R1")), before);
}

#[test]
fn t_tools_08_each_call_is_one_undo_step() {
    let desk = Desk::new();
    let before = desk.bench.snapshot().project.clone();
    desk.edit(json!([
        { "type": "set_outline", "shapes": [{ "type": "circle", "center": [0, 0], "radius": 30 }] },
        { "type": "place", "component": "R1", "at": [0, 0] },
        { "type": "add_footprint", "footprint": "Resistor_SMD:R_0603_1608Metric", "at": [10, 0] },
    ]));
    assert_eq!(desk.items("outline")[0]["type"], "circle");
    desk.bench.change("undo", json!({}));
    assert_eq!(desk.bench.snapshot().project, before);
}

#[test]
fn t_tools_09_edits_of_a_board_that_make_no_sense_say_which_one_and_why() {
    let desk = Desk::new();
    let nowhere = "00000000-0000-4000-8000-000000000000";
    let footprint = "Resistor_SMD:R_0603_1608Metric";
    let hole = |at: i32| json!({ "type": "add_footprint", "footprint": footprint, "reference": "H", "at": [at, 0] });
    let square = json!([[0, 0], [5, 0], [5, 5]]);
    for (edit, code, expected) in [
        (
            json!({ "type": "set_layers", "copper_layers": 3 }),
            "INVALID_ARGS",
            "edits[1].copper_layers: must be an even",
        ),
        (json!({ "type": "set_minimums", "ring": -1 }), "INVALID_ARGS", "edits[1].ring"),
        (json!({ "type": "set_class", "name": "A", "nets": ["GDN"] }), "NOT_FOUND", "edits[1]: nothing on this board"),
        (
            json!({ "type": "set_class", "name": "A", "via_hole": 0.6 }),
            "INVALID_ARGS",
            "edits[1].via_hole: must be smaller",
        ),
        (json!({ "type": "set_class", "name": "Default", "nets": ["MID"] }), "INVALID_ARGS", "every net that no other"),
        (json!({ "type": "delete_class", "name": "A" }), "NOT_FOUND", "no net class `A`"),
        (json!({ "type": "place", "component": "H", "at": [5, 5] }), "INVALID_ARGS", "several footprints are called H"),
        (json!({ "type": "place", "component": format!("loose:{nowhere}"), "at": [5, 5] }), "NOT_FOUND", "loose:"),
        (json!({ "type": "take_off", "components": ["R7"] }), "NOT_FOUND", "R7 is not on this board"),
        (json!({ "type": "add_footprint", "footprint": "A:B", "at": [5, 5] }), "NOT_FOUND", "A:B"),
        (
            json!({ "type": "add_footprint", "footprint": footprint, "at": [5, 5], "nets": { "9": "MID" } }),
            "NOT_FOUND",
            "pad 9",
        ),
        (json!({ "type": "add_area", "net": "GDN", "layers": ["B.Cu"] }), "NOT_FOUND", "a net `GDN`"),
        (json!({ "type": "add_area", "net": "MID", "layers": ["F.SilkS"] }), "INVALID_ARGS", "edits[1].layers"),
        (
            json!({ "type": "add_keepout", "layers": ["*.Cu"], "outline": [[0, 0], [1, 1]], "forbids": { "vias": true } }),
            "INVALID_ARGS",
            "edits[1].outline",
        ),
        (
            json!({ "type": "add_drawing", "layer": "Edge.Cuts", "shape": { "type": "polygon", "points": square } }),
            "INVALID_ARGS",
            "belongs to the outline",
        ),
        (json!({ "type": "delete", "items": ["R1"] }), "INVALID_ARGS", "`R1` names nothing on a board"),
        (json!({ "type": "delete", "items": [format!("track:{nowhere}")] }), "NOT_FOUND", nowhere),
        (
            json!({ "type": "delete", "items": [format!("component:{nowhere}")] }),
            "INVALID_ARGS",
            "delete it in the schematic",
        ),
        (
            json!({ "type": "delete", "items": [format!("value:component:{nowhere}")] }),
            "INVALID_ARGS",
            "Hide it with place_text",
        ),
        (json!({ "type": "place_text", "component": "R1", "which": "value" }), "INVALID_ARGS", "Place it first"),
        (json!({ "type": "place_text", "component": "R9", "which": "value" }), "NOT_FOUND", "R9"),
    ] {
        // The first edit is fine, and gives a second footprint the same reference.
        let edits =
            if expected.contains("several") { json!([hole(0), hole(10), edit]) } else { json!([hole(0), edit]) };
        let error = desk.bench.refused("edit_board", json!({ "board": desk.board, "edits": edits }));
        assert_eq!(error.code, code, "{edit}: {error}");
        assert!(error.message.contains(expected), "{} does not contain {expected}", error.message);
    }
}

#[test]
fn components_get_suggested_places() {
    let bench = Bench::new();
    let TwoResistors { board, .. } = two_resistors(&bench);
    let one = bench.change("arrange_board", json!({ "board": board, "components": ["r1"] }));
    assert_eq!((&one["placed"], &one["without_room"]["total"]), (&json!(1), &json!(0)), "{one}");
    let rest = bench.change("arrange_board", json!({ "board": board }));
    assert_eq!((&rest["placed"], &rest["open_connections"]), (&json!(1), &json!(1)), "{rest}");
    assert_eq!(bench.snapshot().undo.as_ref().unwrap().label, "Suggest placement");
    let shown = bench.call("get_board", json!({ "board": board })).unwrap();
    assert!(shown["components"].as_array().unwrap().iter().all(|component| component["placed"] == true), "{shown}");

    let unknown = bench.refused("arrange_board", json!({ "board": board, "components": ["R9"] }));
    assert_eq!(unknown.code, "NOT_FOUND");
    let code = format!("return design.arrange_board({{ board: {board}, components: ['R1', 'R2'] }}).placed;");
    let ran = bench.change("run_script", json!({ "code": code }));
    assert_eq!(ran["result"], 2, "{ran}");
}
