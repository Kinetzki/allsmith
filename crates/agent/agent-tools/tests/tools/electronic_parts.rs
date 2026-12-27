//! Parts that an agent describes, and corrections of copies.

use allsmith_electronics_model::{LibraryRef, PinUse};
use serde_json::{Value, json};

use crate::{electronics::two_resistors, support::Bench};

/// A regulator with three pins in a row.
fn regulator(name: &str) -> Value {
    let pin = |number: &str, name: &str, kind: &str| json!({ "number": number, "name": name, "kind": kind });
    let pad = |number: &str, x: f64| json!({ "number": number, "at": [x, -1.5], "size": [0.6, 1.0] });
    json!({
        "name": name,
        "description": "3.3 V regulator",
        "pins": [pin("1", "IN", "power_input"), pin("2", "GND", "power_input"), pin("3", "OUT", "power_output")],
        "body": [2.9, 1.6],
        "height": 1.1,
        "pads": [pad("1", -0.95), pad("2", 0.0), pad("3", 0.95)],
    })
}

fn with_regulator(bench: &Bench) -> Value {
    let circuit = bench.change("add_circuit", json!({ "name": "Supply" }))["circuit"].clone();
    bench.change("define_electronic_part", json!({ "part": regulator("LDO") }));
    let edits = json!([
        { "type": "add_components", "components": [{ "symbol": "Own:LDO", "reference": "U1" }] },
        { "type": "connect", "net": "VIN", "pins": ["U1.1"] },
    ]);
    bench.change("edit_circuit", json!({ "circuit": circuit, "edits": edits }));
    circuit
}

#[test]
fn t_seam_49_a_described_part_is_one_step_and_a_component_gets_both_halves() {
    let bench = Bench::new();
    let circuit = bench.change("add_circuit", json!({ "name": "Supply" }))["circuit"].clone();
    let made = bench.change("define_electronic_part", json!({ "part": regulator("LDO") }));
    assert_eq!((&made["symbol"], &made["footprint"]), (&json!("Own:LDO"), &json!("Own:LDO")));
    let count = || {
        let project = bench.session.snapshot().project.clone();
        (project.symbols.len(), project.footprints.len())
    };
    assert_eq!(count(), (1, 1));
    bench.change("undo", json!({}));
    assert_eq!(count(), (0, 0), "both came in one step");
    bench.change("redo", json!({}));

    let edits = json!([{ "type": "add_components", "components": [{ "symbol": "Own:LDO" }] }]);
    let added = bench.change("edit_circuit", json!({ "circuit": circuit, "edits": edits }));
    assert_eq!(added["components"][0]["reference"], "U1");
    let project = bench.session.snapshot().project.clone();
    let component = &project.circuits[0].components[0];
    let own = Some(LibraryRef::own("LDO"));
    assert_eq!((component.symbol, component.footprint), (project.symbols[0].id, Some(project.footprints[0].id)));
    assert_eq!((&project.symbols[0].source, &project.footprints[0].source), (&own, &own));
    assert_eq!(count(), (1, 1), "the project's copies are used, not copied again");
}

#[test]
fn t_tools_35_an_agent_adds_a_part_to_the_own_library_and_replaces_none_there() {
    let bench = Bench::new();
    bench.change("define_electronic_part", json!({ "part": regulator("LDO") }));
    let revision = bench.revision();
    let add = |kind: &str, name: &str| bench.call("add_to_library", json!({ "kind": kind, "name": name }));
    assert_eq!(add("symbol", "Own:Missing").unwrap_err().code, "NOT_FOUND");
    assert_eq!(add("symbol", "Own:LDO").unwrap()["added"], json!(["Own:LDO", "Own:LDO"]), "with its own footprint");
    assert_eq!(bench.revision(), revision, "the project stays as it is");
    let refused = |kind: &str| {
        let refused = add(kind, "Own:LDO").unwrap_err();
        assert!(refused.code == "FILE_EXISTS" && !refused.message.contains("overwrite"), "{refused}");
    };
    ["symbol", "footprint"].into_iter().for_each(refused);
    let newer = json!([{ "type": "texts", "description": "newer" }]);
    bench.change("edit_electronic_part", json!({ "kind": "symbol", "name": "Own:LDO", "edits": newer }));
    refused("symbol");

    bench.change("undo", json!({}));
    bench.change("undo", json!({}));
    assert!(bench.snapshot().project.symbols.is_empty());
    let kept = bench.call("search_library", json!({ "kind": "symbol", "text": "ldo" })).unwrap();
    assert_eq!(kept["entries"][0], json!({ "name": "Own:LDO", "description": "3.3 V regulator", "pins": 3 }));
}

#[test]
fn t_tools_35_a_component_goes_into_the_own_library_with_its_simulation_model() {
    let bench = Bench::new();
    let circuit = with_regulator(&bench);
    let values = json!({
        "kind": "linear_regulator", "output_voltage": 3.3, "dropout_voltage": 1.1, "output_current": 0.8, "supply_current": 0.005,
    });
    let model = json!({ "type": "data_sheet", "values": values });
    bench.change("add_simulation_model", json!({ "circuit": circuit, "components": ["U1"], "model": model }));
    let add = |reference: &str, circuit: &Value| {
        bench.call("add_to_library", json!({ "kind": "component", "name": reference, "circuit": circuit }))
    };
    fn added(names: &[&str], model: Value, is_old: bool) -> Value {
        json!({ "added": names, "simulation_model": model, "models_differ": false, "model_of_old_value": is_old })
    }
    let with_footprint = added(&["Own:LDO", "Own:LDO"], json!("LDO"), false);
    assert_eq!(add("u1", &Value::Null).unwrap(), with_footprint);
    assert_eq!(add("U1", &circuit).unwrap_err().code, "FILE_EXISTS");
    assert_eq!(add("U7", &Value::Null).unwrap_err().code, "NOT_FOUND");

    let other = bench.change("add_circuit", json!({ "name": "Charger" }))["circuit"].clone();
    let part = json!({ "symbol": "Own:LDO", "reference": "U1", "value": "LDO-5" });
    let edits = json!([{ "type": "add_components", "components": [part] }]);
    bench.change("edit_circuit", json!({ "circuit": other, "edits": edits }));
    let refused = add("U1", &Value::Null).unwrap_err();
    assert_eq!(refused.code, "INVALID_ARGS");
    for (name, id) in [("Supply", &circuit), ("Charger", &other)] {
        assert!(refused.message.contains(&format!("{name} ({})", id.as_str().unwrap())), "{refused}");
    }
    let without_model = added(&["Own:LDO-5"], Value::Null, true);
    assert_eq!(add("U1", &other).unwrap(), without_model, "called like its value, and the model is that of the LDO");
}

#[test]
fn parts_of_the_project_are_found_like_those_of_the_library() {
    let bench = Bench::new();
    let search = |kind: &str| bench.call("search_library", json!({ "kind": kind, "text": "regulator ldo" })).unwrap();
    assert_eq!(search("symbol")["total"], 0);
    bench.change("define_electronic_part", json!({ "part": regulator("LDO") }));
    for kind in ["symbol", "footprint"] {
        let found = search(kind);
        let entry = json!({ "name": "Own:LDO", "description": "3.3 V regulator", "pins": 3 });
        assert_eq!((&found["total"], &found["entries"]), (&json!(1), &json!([entry])), "{kind}");
    }
    let shown = bench.call("get_library_item", json!({ "kind": "footprint", "name": "Own:LDO" })).unwrap();
    assert_eq!((&shown["height"], &shown["pads"][2]["at"]), (&json!(1.1), &json!([0.95, -1.5])));
}

#[test]
fn a_part_that_contradicts_itself_or_exists_already_is_refused() {
    let bench = Bench::new();
    let mut without_pad = regulator("LDO");
    without_pad["pads"].as_array_mut().unwrap().pop();
    let refused = bench.refused("define_electronic_part", json!({ "part": without_pad }));
    assert_eq!(refused.code, "INVALID_ARGS");
    assert!(refused.message.contains('3'), "{}", refused.message);
    bench.change("define_electronic_part", json!({ "part": regulator("LDO") }));
    let twice = bench.refused("define_electronic_part", json!({ "part": regulator("LDO") }));
    assert!(twice.code == "INVALID_ARGS" && twice.message.contains("Own:LDO"), "{}", twice.message);
}

#[test]
fn t_elec_10_corrected_pins_take_their_nets_along() {
    let bench = Bench::new();
    let circuit = with_regulator(&bench);
    let edits = json!([
        { "type": "pin", "number": "1", "new_number": "3" },
        { "type": "pin", "number": "3", "new_number": "1", "name": "VOUT" },
        { "type": "texts", "value": "LDO 3V3" },
    ]);
    let arguments = json!({ "kind": "symbol", "name": "Own:LDO", "edits": edits });
    let corrected = bench.change("edit_electronic_part", arguments);
    assert_eq!(corrected["used_by"], json!({ "total": 1, "first": ["U1"] }));
    let shown = bench.call("get_circuit", json!({ "circuit": circuit })).unwrap();
    assert_eq!(shown["components"][0]["pins"], json!({ "1": null, "2": null, "3": "VIN" }));
    let symbol = bench.call("get_library_item", json!({ "kind": "symbol", "name": "Own:LDO" })).unwrap();
    assert_eq!((&symbol["value"], &symbol["prefix"]), (&json!("LDO 3V3"), &json!("U")));
    let names = |number: &str| {
        let pins = symbol["pins"].as_array().unwrap().iter();
        pins.filter(|pin| pin["number"] == number).map(|pin| pin["name"].clone()).collect::<Vec<_>>()
    };
    assert_eq!((names("1"), names("3")), (vec![json!("VOUT")], vec![json!("IN")]));
}

#[test]
fn pads_of_a_library_footprint_are_corrected_in_the_project_only() {
    let bench = Bench::new();
    two_resistors(&bench);
    let name = "Resistor_SMD:R_0603_1608Metric";
    let read = || bench.call("get_library_item", json!({ "kind": "footprint", "name": name })).unwrap();
    let library = read();
    let edits = json!([
        { "type": "pad", "index": 0, "size": [1.0, 1.2] },
        { "type": "pad", "index": 0, "at": [-0.9, 0] },
        { "type": "height", "height": 0.5 },
    ]);
    let corrected = bench.change("edit_electronic_part", json!({ "kind": "footprint", "name": name, "edits": edits }));
    assert_eq!(corrected["used_by"], json!({ "total": 2, "first": ["R1", "R2"] }));
    let project = bench.session.snapshot().project.clone();
    let footprint = &project.footprints[0];
    let pad = json!({ "at": footprint.pads[0].at, "size": footprint.pads[0].shape.size() });
    assert_eq!(pad, json!({ "at": [-0.9, 0.0], "size": [1.0, 1.2] }));
    assert_eq!(json!(footprint.height), 0.5);
    assert_eq!(read(), library, "the library stays as it is");
}

#[test]
fn t_tools_30_what_was_corrected_is_read_from_the_project() {
    let bench = Bench::new();
    two_resistors(&bench);
    let name = "Resistor_SMD:R_0603_1608Metric";
    let read = |kind: &str, name: &str| {
        bench.call("get_library_item", json!({ "kind": kind, "name": name, "from": "project" }))
    };
    let before = read("footprint", name).unwrap();
    assert_eq!(before, bench.call("get_library_item", json!({ "kind": "footprint", "name": name })).unwrap());
    let edits = json!([{ "type": "pad", "index": 0, "size": [1.0, 1.2] }, { "type": "height", "height": 0.5 }]);
    bench.change("edit_electronic_part", json!({ "kind": "footprint", "name": name, "edits": edits }));
    let after = read("footprint", name).unwrap();
    assert_eq!((&after["pads"][0]["size"], &after["height"]), (&json!([1.0, 1.2]), &json!(0.5)));
    assert_eq!((&after["pads"][1], &after["name"]), (&before["pads"][1], &json!(name)));
    assert_eq!(read("symbol", "Device:MCU").unwrap_err().code, "NOT_FOUND", "the project does not use it");

    // The library's own form comes in as a second copy, and only its name in the project tells the two apart.
    let circuit = bench.change("add_circuit", json!({ "name": "Other" }))["circuit"].clone();
    let new = json!({ "symbol": "Device:R", "reference": "R9", "footprint": name });
    let edits = json!([{ "type": "add_components", "components": [new] }]);
    bench.change("edit_circuit", json!({ "circuit": circuit, "edits": edits }));
    let refused = read("footprint", name).unwrap_err();
    assert!(refused.code == "INVALID_ARGS" && refused.message.contains("R_0603_1608Metric_2"), "{refused}");
    assert_eq!(read("footprint", "R_0603_1608Metric_2").unwrap()["pads"], before["pads"]);
    assert_eq!(read("footprint", "R_0603_1608Metric").unwrap()["pads"], after["pads"]);
}

#[test]
fn corrections_that_make_no_sense_are_refused_with_their_place() {
    let bench = Bench::new();
    with_regulator(&bench);
    let refused = |kind: &str, name: &str, edits: Value| {
        let refused = bench.refused("edit_electronic_part", json!({ "kind": kind, "name": name, "edits": edits }));
        (refused.code, refused.message)
    };
    let (code, message) = refused("symbol", "Own:LDO", json!([{ "type": "pin", "number": "9", "name": "X" }]));
    assert!(code == "NOT_FOUND" && message.contains("edits[0]") && message.contains('9'), "{message}");
    let (code, message) = refused("symbol", "Own:LDO", json!([{ "type": "pin", "number": "1", "new_number": "2" }]));
    assert!(code == "INVALID_ARGS" && message.contains("number 2"), "{message}");
    let (code, message) = refused("symbol", "Own:LDO", json!([{ "type": "height", "height": 1 }]));
    assert!(code == "INVALID_ARGS" && message.contains("pin and texts"), "{message}");
    assert_eq!(refused("footprint", "Device:R", json!([])).0, "NOT_FOUND");
    let usage = bench.session.snapshot().project.circuits[0].components[0].pins["1"].clone();
    assert!(matches!(usage, PinUse::Net { net, .. } if net.as_str() == "VIN"), "nothing has changed");
}
