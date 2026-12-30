//! Circuits and boards through the tools.

use std::sync::Arc;

use allsmith_doc_model::{CircuitId, Command, PageId};
use allsmith_electronics_model::{
    Angle, CircuitEdit, Label, LabelId, MarkId, NetName, PageText, Point, Supply, SupplyId, TextPlace, TextStyle, Turn,
    Wire, WireId, testing::supply,
};
use allsmith_session::{Actor, ChangeRequest};
use serde_json::{Value, json};

use crate::support::Bench;

pub struct TwoResistors {
    pub circuit: Value,
    pub board: Value,
}

pub fn resistor(reference: &str) -> Value {
    json!({ "symbol": "Device:R", "reference": reference, "value": "10k", "footprint": "Resistor_SMD:R_0603_1608Metric" })
}

/// R1 and R2 in series on the net MID, and a board of 50 by 30 mm on which nothing has its place yet.
pub fn two_resistors(bench: &Bench) -> TwoResistors {
    let circuit = bench.change("add_circuit", json!({ "name": "Divider" }))["circuit"].clone();
    let edits = json!([
        { "type": "add_components", "components": [resistor("R1"), resistor("R2")] },
        { "type": "connect", "net": "MID", "pins": ["R1.2", "R2.1"] },
    ]);
    bench.change("edit_circuit", json!({ "circuit": circuit, "edits": edits }));
    let outline = json!([{ "type": "rectangle", "from": [0, 0], "to": [50, 30] }]);
    let arguments = json!({ "name": "Divider", "circuit": circuit, "outline": outline });
    let board = bench.change("add_board", arguments)["board"].clone();
    TwoResistors { circuit, board }
}

pub fn place(reference: &str, at: [f64; 2]) -> Value {
    json!({ "type": "place", "component": reference, "at": at })
}

#[test]
fn t_tools_30_a_component_says_where_it_does_not_belong() {
    let bench = Bench::new();
    let TwoResistors { circuit, board } = two_resistors(&bench);
    let read = |tool: &str, item: &str, id: &Value, of: &str| {
        bench.call(tool, json!({ item: id, "of": of })).unwrap()["components"][0].take()
    };
    let absences = |shown: &Value| {
        let names = ["fitted", "on_board", "in_bill", "in_placement"];
        names.map(|name| shown.get(name).cloned())
    };
    let no = Some(json!(false));
    for (tool, item, id) in [("get_circuit", "circuit", &circuit), ("get_board", "board", &board)] {
        assert_eq!(absences(&read(tool, item, id, "R1")), [None, None, None, None], "{tool}");
    }
    let change = |change: Value| {
        let mut edit = json!({ "type": "change_component", "component": "R1" });
        edit.as_object_mut().unwrap().extend(change.as_object().unwrap().clone());
        bench.change("edit_circuit", json!({ "circuit": circuit, "edits": [edit] }));
    };
    change(json!({ "in_bill": false, "in_placement": false }));
    for (tool, item, id) in [("get_circuit", "circuit", &circuit), ("get_board", "board", &board)] {
        assert_eq!(absences(&read(tool, item, id, "R1")), [None, None, no.clone(), no.clone()], "{tool}");
        assert_eq!(absences(&read(tool, item, id, "R2")), [None, None, None, None], "{tool}");
    }
    change(json!({ "fitted": false, "on_board": false }));
    assert_eq!(absences(&read("get_circuit", "circuit", &circuit, "R1")), [no.clone(), no.clone(), no.clone(), no]);
}

fn track(net: &str, points: Value) -> Value {
    json!({ "type": "add_track", "net": net, "layer": "F.Cu", "points": points })
}

#[test]
fn a_schematic_is_made_and_read_in_the_words_of_people() {
    let bench = Bench::new();
    let found = bench.call("search_library", json!({ "kind": "symbol", "text": "device:r" })).unwrap();
    assert_eq!((&found["total"], &found["entries"][0]["name"]), (&json!(1), &json!("Device:R")));
    let symbol = bench.call("get_library_item", json!({ "kind": "symbol", "name": "Device:MCU" })).unwrap();
    assert_eq!(symbol["pins"][2], json!({ "number": "3", "name": "SDA", "kind": "bidirectional", "unit": 1 }));

    let circuit = bench.change("add_circuit", json!({ "name": "Main" }))["circuit"].clone();
    let edits = json!([{ "type": "add_components", "components": [resistor("R1"), { "symbol": "Device:R" }] }]);
    let added = bench.change("edit_circuit", json!({ "circuit": circuit, "edits": edits }));
    let references: Vec<_> = added["components"].as_array().unwrap().iter().map(|new| &new["reference"]).collect();
    assert_eq!(references, ["R1", "R2"], "the second one got the next free number");
    assert_eq!(added["components"][0]["pins"], json!({ "1": null, "2": null }));

    let edits = json!([{ "type": "connect", "net": "MID", "pins": ["R1.2", "R2.1"] }]);
    let connected = bench.change("edit_circuit", json!({ "circuit": circuit, "edits": edits }));
    assert!(connected.get("components").is_none(), "nothing new");
    let read = |mut arguments: Value| {
        arguments["circuit"] = circuit.clone();
        bench.call("get_circuit", arguments).unwrap()
    };
    let all = read(json!({}));
    assert_eq!((&all["revision"], &all["total"], &all["name"]), (&json!(bench.revision()), &json!(2), &json!("Main")));
    let first = &all["components"][0];
    assert_eq!((&first["value"], &first["symbol"]), (&json!("10k"), &json!("Device:R")));
    assert_eq!(first["footprint"], "Resistor_SMD:R_0603_1608Metric");
    assert_eq!(first["pins"], json!({ "1": null, "2": "MID" }));
    let pins = read(json!({ "list": "pins", "of": "r2" }));
    assert_eq!((&pins["pins"][0]["pin"], &pins["pins"][0]["net"]), (&json!("R2.1"), &json!("MID")));
    let nets = read(json!({ "list": "nets", "of": "MID" }));
    assert_eq!(nets["nets"], json!([{ "net": "MID", "named": true, "pins": ["R1.2", "R2.1"] }]));
}

#[test]
fn what_is_drawn_on_the_pages_is_read_with_the_names_that_edits_take() {
    let bench = Bench::new();
    let added = bench.change("add_circuit", json!({ "name": "Main" }));
    let circuit: CircuitId = serde_json::from_value(added["circuit"].clone()).unwrap();
    let page: PageId = serde_json::from_value(added["page"].clone()).unwrap();
    let ground = supply("GND");
    let at = |x: i64, y: i64| Point::um(x * 1_000, y * 1_000);
    let wire = Wire { id: WireId::new(), from: at(10, 20), to: at(30, 20) };
    let label = Label { id: LabelId::new(), net: NetName::new("SDA"), at: at(30, 20), turn: Turn::Half };
    let supply = Supply {
        id: SupplyId::new(),
        symbol: ground.id,
        net: NetName::new("GND"),
        at: at(10, 40),
        turn: Turn::None,
        mirrored: false,
    };
    let place = TextPlace { at: at(50, 60), angle: Angle::ZERO, style: TextStyle::PAGE, hidden: false };
    let text = PageText { id: MarkId::new(), text: "Read me".into(), place };
    let names = [
        format!("wire:{}", wire.id),
        format!("label:{}", label.id),
        format!("supply:{}", supply.id),
        format!("text:{}", text.id),
    ];
    let edits = vec![CircuitEdit::Draw {
        page,
        wires: vec![wire],
        labels: vec![label],
        supplies: vec![supply],
        texts: vec![text],
    }];
    let commands = vec![Command::AddSymbol { symbol: Arc::new(ground) }, Command::EditCircuit { circuit, edits }];
    let request = ChangeRequest { actor: Actor::User, base_revision: None, commands, label: None };
    bench.session.apply(request).unwrap();

    let read = |list: &str, of: Option<&str>| {
        let shown = bench.call("get_circuit", json!({ "circuit": circuit, "list": list, "of": of })).unwrap();
        shown[list].clone()
    };
    assert_eq!(
        read("wires", None),
        json!([{ "item": names[0], "page": "Page 1", "from": [10.0, 20.0], "to": [30.0, 20.0] }])
    );
    assert_eq!(
        read("labels", Some("SDA")),
        json!([{ "item": names[1], "page": "Page 1", "net": "SDA", "at": [30.0, 20.0], "turn": 180 }])
    );
    let supplies = read("supplies", Some("GND"));
    assert_eq!((&supplies[0]["item"], &supplies[0]["at"]), (&json!(names[2]), &json!([10.0, 40.0])));
    let texts = read("texts", Some("Page 1"));
    assert_eq!(
        (&texts[0]["item"], &texts[0]["text"], &texts[0]["size"]),
        (&json!(names[3]), &json!("Read me"), &json!(1.27))
    );
    for (list, of) in [("wires", "Page 2"), ("labels", "GND"), ("supplies", "SDA"), ("texts", "Page 2")] {
        assert_eq!(read(list, Some(of)), json!([]), "{list} of {of}");
    }
}

#[test]
fn a_board_is_placed_connected_and_exported() {
    let bench = Bench::new();
    let TwoResistors { board, .. } = two_resistors(&bench);
    let read = |list: &str| bench.call("get_board", json!({ "board": board, "list": list })).unwrap();
    let start = read("components");
    assert_eq!(
        (&start["open_connections"], &start["bounds"]),
        (&json!(1), &json!({ "min": [0.0, 0.0], "max": [50.0, 30.0] }))
    );
    assert_eq!(start["components"][0]["placed"], false);

    let edits = json!([place("R1", [10.0, 15.0]), place("r2", [20.0, 15.0])]);
    bench.change("edit_board", json!({ "board": board, "edits": edits }));
    let pads = read("pads");
    let at = |name: &str| {
        let pad = pads["pads"].as_array().unwrap().iter().find(|pad| pad["pad"] == name).unwrap();
        (pad["at"].clone(), pad["net"].clone(), pad["layers"].clone())
    };
    let (from, net, layers) = at("R1.2");
    assert_eq!((&from, &net), (&json!([10.825, 15.0]), &json!("MID")));
    assert!(layers.as_array().unwrap().contains(&json!("F.Cu")));
    let open = read("open");
    assert_eq!((&open["open"][0]["from"]["pad"], &open["open"][0]["to"]["pad"]), (&json!("R1.2"), &json!("R2.1")));

    let edits = json!([track("MID", json!([from, at("R2.1").0]))]);
    let laid = bench.change("edit_board", json!({ "board": board, "edits": edits }));
    assert_eq!(laid["open_connections"], 0);
    let tracks = read("tracks");
    assert_eq!((&tracks["tracks"][0]["width"], &tracks["total"]), (&json!(0.2), &json!(1)), "the rules set the width");
    let mid = json!({ "net": "MID", "pads": ["R1.2", "R2.1"], "length": 8.35, "vias": 0 });
    assert_eq!(read("nets")["nets"], json!([mid]));

    let item = json!({ "type": "board", "id": board });
    let export = |path: &str| {
        let arguments = json!({ "item": item, "format": "fabrication", "path": path, "despite_problems": true });
        bench.call("export_file", arguments)
    };
    export("divider.zip").unwrap();
    assert!(bench.repository.export("divider.zip").is_some());
    assert_eq!(export("divider.pdf").unwrap_err().code, "INVALID_ARGS");
}

#[test]
fn t_tools_78_an_export_for_jlcpcb_names_the_components_without_an_order_number() {
    let bench = Bench::new();
    let TwoResistors { circuit, board } = two_resistors(&bench);
    let edits = json!([place("R1", [10.0, 15.0]), place("R2", [20.0, 15.0])]);
    bench.change("edit_board", json!({ "board": board, "edits": edits }));
    let set = |reference: &str, field: &str, text: &str| {
        let edit = json!({ "type": "change_component", "component": reference, "fields": { field: text } });
        bench.change("edit_circuit", json!({ "circuit": circuit, "edits": [edit] }));
    };
    let export = |item: &str, id: &Value, path: &str, despite_problems: bool| {
        let item = json!({ "type": item, "id": id });
        let arguments = json!({ "item": item, "format": "jlcpcb", "path": path, "despite_problems": despite_problems });
        bench.call("export_file", arguments)
    };
    let first = export("board", &board, "first", true).unwrap();
    assert_eq!(first["without_number"], json!({ "total": 2, "first": ["R1", "R2"] }));
    assert!(bench.repository.export("first/cpl.csv").is_some());
    set("R1", "LCSC Part #", "C25804");
    set("R2", "LCSC Part #", "C25804");
    let second = export("board", &board, "second", true).unwrap();
    assert_eq!((&second["path"], second.get("without_number")), (&json!("second"), None));

    assert_eq!(export("board", &board, "third", false).unwrap_err().code, "BOARD_HAS_PROBLEMS");
    assert_eq!(export("circuit", &circuit, "third", true).unwrap_err().code, "INVALID_ARGS");
    set("R2", "JLCPCB turn", "left");
    let refused = export("board", &board, "third", true).unwrap_err();
    assert_eq!((&*refused.code, &refused.details["reference"]), ("INVALID_ARGS", &json!("R2")));
    assert!(bench.repository.export("third/cpl.csv").is_none());
}

#[test]
fn t_tools_80_an_export_for_jlcpcb_names_the_parts_that_the_user_solders() {
    let bench = Bench::new();
    let TwoResistors { circuit, board } = two_resistors(&bench);
    let edits = json!([place("R1", [10.0, 15.0]), place("R2", [20.0, 15.0])]);
    bench.change("edit_board", json!({ "board": board, "edits": edits }));
    let set = |reference: &str, what: &str, value: bool| {
        let edit = json!({ "type": "change_component", "component": reference, what: value });
        bench.change("edit_circuit", json!({ "circuit": circuit, "edits": [edit] }));
    };
    let by_hand = |path: &str| {
        let item = json!({ "type": "board", "id": board });
        let arguments = json!({ "item": item, "format": "jlcpcb", "path": path, "despite_problems": true });
        bench.call("export_file", arguments).unwrap().get("by_hand").cloned()
    };
    assert_eq!(by_hand("all"), None);
    set("R2", "in_placement", false);
    assert_eq!(by_hand("one"), Some(json!({ "total": 1, "first": ["R2"] })));
    set("R1", "in_placement", false);
    assert_eq!(by_hand("both"), Some(json!({ "total": 2, "first": ["R1", "R2"] })));
    set("R1", "fitted", false);
    assert_eq!(by_hand("nobody solders the other"), Some(json!({ "total": 1, "first": ["R2"] })));
    set("R2", "in_placement", true);
    assert_eq!(by_hand("back again"), None);
}

#[test]
fn placing_again_keeps_what_is_left_out() {
    let bench = Bench::new();
    let TwoResistors { board, .. } = two_resistors(&bench);
    let turned = json!({ "type": "place", "component": "R1", "at": [10, 15], "angle": 90, "side": "back" });
    bench.change("edit_board", json!({ "board": board, "edits": [turned] }));
    let locked = json!({ "type": "place", "component": "R1", "at": [12, 15], "locked": true });
    bench.change("edit_board", json!({ "board": board, "edits": [locked] }));
    let shown = bench.call("get_board", json!({ "board": board, "of": "R1" })).unwrap()["components"][0].clone();
    assert_eq!((&shown["at"], &shown["angle"]), (&json!([12.0, 15.0]), &json!(90.0)));
    assert_eq!((&shown["side"], &shown["locked"], &shown["placed"]), (&json!("back"), &json!(true), &json!(true)));
    let moved = bench.refused("edit_board", json!({ "board": board, "edits": [place("R1", [14.0, 15.0])] }));
    assert_eq!(moved.code, "LOCKED");
}

#[test]
fn edits_that_make_no_sense_change_nothing_and_say_why() {
    let bench = Bench::new();
    let TwoResistors { circuit, board } = two_resistors(&bench);
    let mcu = json!([{ "type": "add_components", "components": [{ "symbol": "Device:MCU", "reference": "U1" }] }]);
    bench.change("edit_circuit", json!({ "circuit": circuit, "edits": mcu }));
    let connect = |pin: &str| json!([{ "type": "connect", "net": "GND", "pins": ["R1.1", pin] }]);
    for (edits, code, expected) in [
        (connect("U1.GND"), "AMBIGUOUS_PIN", "2, 5"),
        (connect("U1.17"), "NOT_FOUND", "U1.17"),
        (connect("U7.1"), "NOT_FOUND", "U7"),
        (json!([{ "type": "add_components", "components": [resistor("R1")] }]), "REFERENCE_TAKEN", "R1"),
        (json!([{ "type": "add_components", "components": [{ "symbol": "Device:X" }] }]), "NOT_FOUND", "Device:X"),
    ] {
        let error = bench.refused("edit_circuit", json!({ "circuit": circuit, "edits": edits }));
        assert_eq!(error.code, code, "{error}");
        assert!(error.message.contains(expected), "{} does not contain {expected}", error.message);
    }
    for (edits, code, expected) in [
        (
            json!([place("R1", [10.0, 15.0]), place("U1", [20.0, 15.0])]),
            "NOT_FOUND",
            "edits[1]: U1 is not on this board",
        ),
        (json!([track("GDN", json!([[0, 0], [1, 1]]))]), "NOT_FOUND", "a net `GDN`"),
        (json!([track("MID", json!([[0, 0]]))]), "INVALID_ARGS", "at least two"),
        (
            json!([{ "type": "add_track", "net": "MID", "layer": "In3.Cu", "points": [[0, 0], [1, 1]] }]),
            "INVALID_ARGS",
            "edits[0]",
        ),
        (json!([{ "type": "add_via", "net": "MID", "at": [5, 5], "hole": 2 }]), "INVALID_ARGS", "edits[0]"),
    ] {
        let error = bench.refused("edit_board", json!({ "board": board, "edits": edits }));
        assert_eq!(error.code, code, "{error}");
        assert!(error.message.contains(expected), "{} does not contain {expected}", error.message);
    }
    let second = bench.refused("add_board", json!({ "name": "Second", "circuit": circuit }));
    assert_eq!(second.code, "INVALID_ARGS", "{second}");
}

#[test]
fn a_script_makes_circuit_and_board_as_one_undo_step() {
    let bench = Bench::new();
    let before = bench.snapshot().project.clone();
    let code = "
        const { circuit } = design.add_circuit({ name: 'Ladder' });
        const footprint = design.search_library({ kind: 'footprint', text: '0603' }).entries[0].name;
        const components = [1, 2, 3].map(() => ({ symbol: 'Device:R', footprint }));
        const added = design.edit_circuit({ circuit, edits: [{ type: 'add_components', components }] });
        const names = added.components.map((component) => component.reference);
        design.edit_circuit({ circuit, edits: [
            { type: 'connect', net: 'A', pins: [names[0] + '.2', names[1] + '.1'] },
            { type: 'connect', net: 'B', pins: [names[1] + '.2', names[2] + '.1'] },
        ] });
        const { board } = design.add_board({ name: 'Ladder', circuit });
        const edits = names.map((component, column) => ({ type: 'place', component, at: [10 * column, 0] }));
        return design.edit_board({ board, edits }).open_connections;
    ";
    let ran = bench.change("run_script", json!({ "code": code }));
    assert_eq!(ran["result"], 2);
    bench.change("undo", json!({}));
    assert_eq!(bench.snapshot().project, before);
}
