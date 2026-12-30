//! Every kind of edit of a schematic, in the words of agents.

use allsmith_electronics_model::LibraryRef;
use allsmith_kicad_format::LeftOut;
use allsmith_part_library::PartSimulation;
use serde_json::{Value, json};

use crate::support::Bench;

/// A schematic with R1 at (50.8, 101.6) and R2 at (76.2, 101.6), whose pins end 3.81 mm above and below that.
struct Schematic {
    bench: Bench,
    circuit: Value,
    page: Value,
}

impl Schematic {
    fn new() -> Self {
        let bench = Bench::new();
        let added = bench.change("add_circuit", json!({ "name": "Main" }));
        let schematic = Self { bench, circuit: added["circuit"].clone(), page: added["page"].clone() };
        let resistor = |x: f64| json!({ "symbol": "Device:R", "value": "10k", "at": [x, 101.6] });
        schematic.edit(json!([{ "type": "add_components", "components": [resistor(50.8), resistor(76.2)] }]));
        schematic
    }

    fn edit(&self, edits: Value) -> Value {
        self.bench.change("edit_circuit", json!({ "circuit": self.circuit, "edits": edits }))
    }

    fn refused(&self, edit: Value) -> (String, String) {
        let error = self.bench.refused("edit_circuit", json!({ "circuit": self.circuit, "edits": [edit] }));
        (error.code, error.message)
    }

    fn list(&self, list: &str) -> Value {
        let arguments = json!({ "circuit": self.circuit, "list": list });
        self.bench.call("get_circuit", arguments).unwrap()[list].clone()
    }

    fn component(&self, reference: &str) -> Value {
        let arguments = json!({ "circuit": self.circuit, "of": reference });
        self.bench.call("get_circuit", arguments).unwrap()["components"][0].clone()
    }

    fn pages(&self) -> Value {
        self.bench.call("get_circuit", json!({ "circuit": self.circuit })).unwrap()["pages"].clone()
    }
}

#[test]
fn t_tools_08_components_are_changed_and_deleted() {
    let schematic = Schematic::new();
    schematic.edit(json!([{
        "type": "change_component",
        "component": "R1",
        "reference": "R7",
        "value": "22k",
        "footprint": "Resistor_SMD:R_0603_1608Metric",
        "fitted": false,
        "fields": { "Manufacturer": "Yageo" },
    }]));
    let changed = schematic.component("R7");
    assert_eq!((&changed["value"], &changed["fitted"]), (&json!("22k"), &json!(false)));
    assert!(changed.get("on_board").is_none(), "only what is unusual: {changed}");
    assert_eq!(changed["footprint"], "Resistor_SMD:R_0603_1608Metric");
    assert_eq!(changed["fields"], json!({ "Manufacturer": "Yageo" }));
    schematic.edit(json!([{ "type": "change_component", "component": "R7", "fields": { "Manufacturer": null } }]));
    assert!(schematic.component("R7").get("fields").is_none());

    schematic.edit(json!([{ "type": "delete_components", "components": ["R7"] }]));
    assert!(schematic.component("R7").is_null());
    assert_eq!(schematic.component("R2")["reference"], "R2");
}

#[test]
fn t_session_44_an_agent_reads_which_model_of_the_library_could_not_be_used() {
    let schematic = Schematic::new();
    let reason = LeftOut { file: "diodes.lib".into(), what: "a model for noise".into(), count: 1, line: 7 };
    let refused = PartSimulation { model: None, left_out: vec![reason.clone()] };
    schematic.bench.library.add_simulation(LibraryRef::new("Device", "D"), refused);
    let add =
        |symbol: &str| schematic.edit(json!([{ "type": "add_components", "components": [{ "symbol": symbol }] }]));
    let added = add("Device:D");
    assert_eq!(added["components"][0]["reference"], "D1");
    assert_eq!(added["left_out"], json!({ "total": 1, "first": [reason] }));
    assert!(add("Device:R").get("left_out").is_none());
}

#[test]
fn t_tools_08_what_is_moved_stays_connected() {
    let schematic = Schematic::new();
    let wire = json!([[50.8, 105.41], [50.8, 110.49], [76.2, 110.49], [76.2, 105.41]]);
    schematic.edit(json!([{ "type": "add_wires", "page": schematic.page, "wires": [wire] }]));
    let pins = |net: &Value| net["pins"].clone();
    let joined = || schematic.list("nets").as_array().unwrap().iter().any(|net| pins(net) == json!(["R1.1", "R2.1"]));
    assert_eq!(schematic.list("wires").as_array().unwrap().len(), 3);
    assert!(joined(), "{}", schematic.list("nets"));

    schematic.edit(json!([{ "type": "place", "component": "R2", "at": [101.6, 101.6] }]));
    assert_eq!(schematic.component("R2")["places"][0]["at"], json!([101.6, 101.6]));
    assert!(joined(), "{}", schematic.list("nets"));

    let turned = json!({ "type": "move", "items": ["R1"], "turn": 180, "around": [50.8, 101.6], "by": [0, 2.54] });
    schematic.edit(json!([turned]));
    let place = schematic.component("R1")["places"][0].clone();
    assert_eq!((&place["at"], &place["turn"]), (&json!([50.8, 104.14]), &json!(180)));
    assert!(joined(), "{}", schematic.list("nets"));
}

#[test]
fn t_tools_122_blocks_are_duplicated_and_components_renumbered() {
    let schematic = Schematic::new();
    let copied = schematic.edit(json!([
        { "type": "connect", "net": "IN", "pins": ["R1.1"] },
        { "type": "connect", "net": "MID", "pins": ["R1.2", "R2.1"] },
        { "type": "duplicate", "items": ["R2", "R1"] },
    ]));
    let new: Vec<_> =
        copied["components"].as_array().unwrap().iter().map(|new| (&new["reference"], &new["pins"])).collect();
    let (first, second) = (json!({ "1": "IN", "2": "MID" }), json!({ "1": "MID", "2": null }));
    assert_eq!(new, [(&json!("R3"), &first), (&json!("R4"), &second)], "in the order of the originals");
    assert!(copied.get("renamed").is_none(), "{copied}");
    let there = schematic.edit(json!([{ "type": "duplicate", "items": ["R1"], "by": [0, -63.5] }]));
    assert_eq!(there["components"][0]["places"][0]["at"], json!([50.8, 38.1]));

    let renamed = schematic.edit(json!([{ "type": "renumber", "order": "columns" }]))["renamed"].clone();
    let expected = [("R2", "R4"), ("R3", "R2"), ("R4", "R5"), ("R5", "R3")];
    let expected = expected.map(|(from, to)| json!({ "from": from, "to": to }));
    assert_eq!(renamed, json!({ "total": 4, "first": expected }));
    let revision = schematic.bench.revision();
    let again = schematic.edit(json!([{ "type": "renumber", "order": "columns" }]));
    assert!(again.get("renamed").is_none(), "{again}");
    assert_eq!(schematic.bench.revision(), revision, "nothing is left to do");
    let only = schematic.edit(json!([{ "type": "renumber", "components": ["R4", "R5"] }]));
    assert!(only.get("renamed").is_none(), "R1 to R3 keep their numbers: {only}");
}

#[test]
fn t_tools_08_nets_are_named_joined_and_left_open() {
    let schematic = Schematic::new();
    schematic.edit(json!([
        { "type": "connect", "net": "IN", "pins": ["R1.1"] },
        { "type": "connect", "net": "OUT", "pins": ["R1.2", "R2.1"] },
        { "type": "leave_open", "pins": ["R2.2"] },
    ]));
    assert_eq!(schematic.component("R1")["pins"], json!({ "1": "IN", "2": "OUT" }));
    assert_eq!(schematic.component("R2")["unused"], json!(["2"]));

    schematic.edit(json!([{ "type": "rename_net", "from": "OUT", "to": "MID" }]));
    assert_eq!(schematic.component("R2")["pins"]["1"], "MID");
    let (code, message) = schematic.refused(json!({ "type": "rename_net", "from": "MID", "to": "IN" }));
    assert_eq!(code, "NETS_WOULD_JOIN", "{message}");
    schematic.edit(json!([{ "type": "rename_net", "from": "MID", "to": "IN", "joins": true }]));
    assert_eq!(schematic.component("R1")["pins"], json!({ "1": "IN", "2": "IN" }));

    schematic.edit(json!([{ "type": "disconnect", "pins": ["R1.1", "R2.2"] }]));
    assert_eq!(schematic.component("R1")["pins"], json!({ "1": null, "2": "IN" }));
    assert!(schematic.component("R2").get("unused").is_none());
}

#[test]
fn t_tools_08_drawings_for_people_are_made_and_deleted() {
    let schematic = Schematic::new();
    let page = &schematic.page;
    schematic.edit(json!([
        { "type": "add_wires", "page": page, "wires": [[[50.8, 105.41], [50.8, 111.76]]] },
        { "type": "add_labels", "page": page, "labels": [{ "net": "IN", "at": [50.8, 111.76], "turn": 90 }] },
        { "type": "add_supplies", "page": page, "supplies": [{ "symbol": "Device:GND", "at": [50.8, 97.79] }] },
        { "type": "add_texts", "page": page, "texts": [{ "text": "Divider", "at": [20, 150], "size": 2.5 }] },
    ]));
    assert_eq!(schematic.component("R1")["pins"], json!({ "1": "IN", "2": "GND" }));
    let text = schematic.list("texts")[0].clone();
    assert_eq!((&text["text"], &text["size"]), (&json!("Divider"), &json!(2.5)));

    let lists = ["wires", "labels", "supplies", "texts"];
    let drawn = lists.map(|list| schematic.list(list)[0]["item"].clone());
    schematic.edit(json!([{ "type": "delete", "items": drawn }]));
    for list in lists {
        let left = schematic.list(list);
        let are_of_components = left.as_array().unwrap().iter().all(|item| item["component"].is_string());
        assert!(are_of_components, "{list}: {left}");
    }
    assert_eq!(schematic.component("R1")["pins"], json!({ "1": null, "2": null }));
}

#[test]
fn t_tools_16_an_agent_sees_and_places_the_texts_of_a_component() {
    let schematic = Schematic::new();
    let texts = |of: &str| {
        let arguments = json!({ "circuit": schematic.circuit, "list": "texts", "of": of });
        schematic.bench.call("get_circuit", arguments).unwrap()["texts"].as_array().unwrap().clone()
    };
    let before = texts("r1");
    let words =
        |texts: &[Value]| texts.iter().map(|text| (text["which"].clone(), text["text"].clone())).collect::<Vec<_>>();
    assert_eq!(words(&before), [(json!("reference"), json!("R1")), (json!("value"), json!("10k"))]);
    assert_eq!((&before[0]["component"], &before[0]["unit"]), (&json!("R1"), &json!(1)));
    assert_eq!(texts("Page 1").len(), 4, "R1 and R2 stand on it");

    schematic.edit(json!([
        { "type": "place_text", "component": "R1", "which": "reference", "at": [58.42, 104.14], "turn": 90 },
        { "type": "place_text", "component": "R1", "which": "value", "hidden": true },
    ]));
    let after = texts("R1");
    assert_eq!((&after[0]["at"], &after[0]["angle"]), (&json!([58.42, 104.14]), &json!(90.0)));
    assert!(after[0].get("hidden").is_none());
    assert_eq!((&after[1]["at"], &after[1]["hidden"]), (&before[1]["at"], &json!(true)));

    let item = &before[0]["item"];
    schematic.edit(json!([{ "type": "move", "items": [item], "by": [0, 2.54] }]));
    assert_eq!(texts("R1")[0]["at"], json!([58.42, 106.68]));
    schematic.edit(json!([{ "type": "delete", "items": [item] }]));
    assert_eq!(texts("R1")[0]["hidden"], true);
    schematic.edit(json!([
        { "type": "place_text", "component": "R1", "which": "reference", "reset": true },
        { "type": "place_text", "component": "R1", "which": "value", "reset": true },
    ]));
    assert_eq!(texts("R1"), before);
}

#[test]
fn t_tools_08_pages_come_and_go_with_what_stands_on_them() {
    let schematic = Schematic::new();
    schematic.edit(json!([{ "type": "add_page", "name": "Power", "size": [420, 297] }, { "type": "add_page" }]));
    let pages = schematic.pages();
    let names: Vec<_> = pages.as_array().unwrap().iter().map(|page| page["name"].clone()).collect();
    assert_eq!(names, ["Page 1", "Power", "Page 3"]);
    assert_eq!((&pages[1]["size"], &pages[2]["size"]), (&json!([420.0, 297.0]), &json!([420.0, 297.0])));

    let power = &pages[1]["id"];
    schematic.edit(json!([
        { "type": "change_page", "page": power, "name": "Supply" },
        { "type": "place", "component": "R2", "page": power, "at": [50.8, 101.6] },
    ]));
    assert_eq!(schematic.component("R2")["places"][0]["page"], "Supply");
    schematic.edit(json!([{ "type": "delete_page", "page": power }]));
    assert!(schematic.component("R2").is_null(), "no other unit of it stands elsewhere");
    assert_eq!(schematic.pages().as_array().unwrap().len(), 2);
}

#[test]
fn t_tools_08_each_list_of_edits_is_one_undo_step() {
    let schematic = Schematic::new();
    let before = schematic.bench.snapshot().project.clone();
    schematic.edit(json!([
        { "type": "connect", "net": "MID", "pins": ["R1.2", "R2.1"] },
        { "type": "delete_components", "components": ["R2"] },
        { "type": "add_page" },
    ]));
    schematic.bench.change("undo", json!({}));
    assert_eq!(schematic.bench.snapshot().project, before);
}

#[test]
fn t_tools_09_edits_of_a_schematic_that_make_no_sense_say_which_one_and_why() {
    let schematic = Schematic::new();
    let page = &schematic.page;
    let nowhere = "00000000-0000-4000-8000-000000000000";
    for (edit, code, expected) in [
        (json!({ "type": "change_component", "component": "R9", "value": "1k" }), "NOT_FOUND", "R9"),
        (json!({ "type": "change_component", "component": "R1", "reference": "r2" }), "REFERENCE_TAKEN", "2"),
        (json!({ "type": "place", "component": "R1", "unit": 2 }), "INVALID_ARGS", "edits[0]"),
        (json!({ "type": "place", "component": "R1", "at": [3000, 0] }), "INVALID_ARGS", "edits[0]"),
        (json!({ "type": "move", "items": ["R1"], "turn": 90 }), "INVALID_ARGS", "around"),
        (json!({ "type": "move", "items": ["R1.1"], "by": [1, 1] }), "NOT_FOUND", "R1.1"),
        (json!({ "type": "delete", "items": [format!("wire:{nowhere}")] }), "NOT_FOUND", nowhere),
        (json!({ "type": "delete", "items": ["wire:7"] }), "INVALID_ARGS", "edits[0].items[0]"),
        (json!({ "type": "delete_page", "page": page }), "INVALID_ARGS", "page"),
        (json!({ "type": "add_page", "size": [0, 100] }), "INVALID_ARGS", "size"),
        (json!({ "type": "add_wires", "page": page, "wires": [[[0, 0]]] }), "INVALID_ARGS", "edits[0].wires[0]"),
        (json!({ "type": "add_wires", "page": nowhere, "wires": [[[0, 0], [1, 0]]] }), "INVALID_ARGS", "edits[0].page"),
        (json!({ "type": "add_labels", "page": page, "labels": [{ "net": "", "at": [0, 0] }] }), "INVALID_ARGS", "net"),
        (
            json!({ "type": "add_supplies", "page": page, "supplies": [{ "symbol": "Device:X", "at": [0, 0] }] }),
            "NOT_FOUND",
            "Device:X",
        ),
        (json!({ "type": "rename_net", "from": "NOPE", "to": "A" }), "NOT_FOUND", "NOPE"),
        (json!({ "type": "leave_open", "pins": ["R1.7"] }), "NOT_FOUND", "R1.7"),
        (json!({ "type": "place_text", "component": "R9", "which": "value" }), "NOT_FOUND", "R9"),
        (
            json!({ "type": "place_text", "component": "R1", "unit": 2, "which": "value" }),
            "INVALID_ARGS",
            "edits[0].unit",
        ),
        (json!({ "type": "place_text", "component": "R1", "which": "name" }), "INVALID_ARGS", "`reference` or `value`"),
        (json!({ "type": "add_page", "colour": "red" }), "INVALID_ARGS", "colour"),
    ] {
        let (found, message) = schematic.refused(edit.clone());
        assert_eq!(found, code, "{edit}: {message}");
        assert!(message.contains(expected), "{edit}: {message} does not contain {expected}");
    }
}
