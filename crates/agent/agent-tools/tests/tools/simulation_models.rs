//! Models for the simulator, as an agent gives them to components.

use allsmith_simulator_client::{SimulatorProgram, testing::FakeSimulator};
use serde_json::{Value, json};

use crate::support::Bench;

/// Half of what goes in comes out, whatever stands there as a load.
const HALF: &str = ".tran 1u 1m\n.subckt HALF GND VI VO\ne1 VO GND VI GND 0.5\n.ends HALF\n";
const DIGITAL: &str = ".subckt HALF GND VI VO\nr1 VI VO 1k\nu1 buf a b c\n.ends HALF\n";

/// 5 V at `VIN` go into the regulator `U1`, and `R1` stands at what comes out of it. `U2` is another one.
fn supply(bench: &Bench) -> Value {
    let part = |symbol: &str, reference: &str, value: &str| json!({ "symbol": format!("Device:{symbol}"), "reference": reference, "value": value });
    let regulator = |reference: &str| part("AMS1117-3.3", reference, "AMS1117-3.3");
    let connect = |net: &str, pins: &[&str]| json!({ "type": "connect", "net": net, "pins": pins });
    let circuit = bench.change("add_circuit", json!({ "name": "Supply" }))["circuit"].clone();
    let edits = json!([
        { "type": "add_components", "components": [regulator("U1"), regulator("U2"), part("R", "R1", "1k")] },
        connect("GND", &["U1.1", "U2.1", "R1.1"]),
        connect("VIN", &["U1.3", "U2.3"]),
        connect("OUT", &["U1.2", "R1.2"]),
    ]);
    bench.change("edit_circuit", json!({ "circuit": circuit, "edits": edits }));
    circuit
}

fn simulated(bench: &Bench, circuit: &Value) -> Value {
    let setup = json!({
        "sources": [
            { "name": "supply", "plus": { "net": "VIN" }, "gives": { "voltage": { "type": "constant", "value": 5 } } },
        ],
        "calculation": { "type": "at_rest" },
        "measurements": [
            { "name": "output", "of": { "voltage": { "plus": { "net": "OUT" } } }, "value": { "type": "at_rest" } },
        ],
    });
    bench.call("simulate_circuit", json!({ "circuit": circuit, "test_setup": setup })).unwrap()
}

fn models(bench: &Bench, circuit: &Value) -> Value {
    bench.call("get_circuit", json!({ "circuit": circuit, "list": "models" })).unwrap()
}

#[test]
fn t_tools_23_a_component_gets_a_model_and_the_result_says_where_it_comes_from() {
    let bench = Bench::simulated_by(SimulatorProgram::beside_current_exe().unwrap());
    bench.repository.add_external("models/half.lib", HALF);
    let circuit = supply(&bench);
    let without = simulated(&bench, &circuit);
    assert_eq!(without["rests_on"]["left_out"]["total"], 2);
    assert_eq!(without["measurements"][0]["without"], json!(["U1"]));

    let values = json!({
        "kind": "linear_regulator", "output_voltage": 3.3, "dropout_voltage": 1.1, "output_current": 0.8, "supply_current": 0.005,
    });
    for (model, name, origin) in [
        (json!({ "type": "file", "path": "models/half.lib" }), "HALF", "file"),
        (json!({ "type": "text", "text": HALF }), "HALF", "file"),
        (json!({ "type": "data_sheet", "values": values }), "AMS1117-3.3", "data_sheet"),
    ] {
        let revision = bench.revision();
        let arguments = json!({ "circuit": circuit, "components": ["u1"], "model": model });
        let given = bench.change("add_simulation_model", arguments);
        assert_eq!((&given["name"], &given["components"]), (&json!(name), &json!(["U1"])), "{given}");
        assert_eq!((&given["revision"], &given["refused"]), (&json!(revision + 1), &json!([])));
        let left_out = if origin == "file" {
            json!({ "total": 1, "first": [{ "line": 1, "statement": ".tran 1u 1m" }] })
        } else {
            json!([])
        };
        assert_eq!(given["left_out"], left_out);

        let result = simulated(&bench, &circuit);
        let used = &result["rests_on"]["models"]["first"][0];
        assert_eq!((&used["name"], &used["origin"]), (&json!(name), &json!(origin)), "{result}");
        assert_eq!(used["components"][0]["reference"], "U1");
        assert_eq!(result["rests_on"]["left_out"]["total"], 1, "U2 still has none");
        if origin == "file" {
            let volts = result["measurements"][0]["value"].as_f64().unwrap();
            assert!((volts - 2.5).abs() < 0.001, "{result}");
        }
        bench.change("undo", json!({}));
    }
}

#[test]
fn t_tools_36_both_replies_say_what_a_mosfet_lacks() {
    let bench = Bench::simulated_by(FakeSimulator::at_rest(&[0.0, 5.0]));
    let circuit = supply(&bench);
    let what_it_lacks = |values: &Value| {
        // These tests have no symbol of a transistor.
        let pins = json!([{ "D": "2", "G": "3", "S": "1" }]);
        let model = json!({ "type": "data_sheet", "values": values });
        let arguments = json!({ "circuit": circuit, "components": ["U1"], "model": model, "pins": pins });
        let given = bench.change("add_simulation_model", arguments);
        let result = simulated(&bench, &circuit);
        let used = &result["rests_on"]["models"]["first"][0];
        assert_eq!(used["origin"], "data_sheet", "{result}");
        [given.get("lacks").cloned(), used.get("lacks").cloned()]
    };
    let mut values = json!({
        "kind": "mosfet", "channel": "n", "threshold_voltage": 1.1, "on_resistance": 0.03, "gate_voltage": 4.5,
        "input_capacitance": 6.3e-10,
    });
    let [given, used] = what_it_lacks(&values).map(|lacks| lacks.unwrap().as_str().unwrap().to_owned());
    assert!(given.starts_with("the charge between gate and drain, so it switches too fast"), "{given}");
    assert_eq!(given, used);
    (values["gate_drain_charge"], values["drain_voltage"]) = (json!(1.8e-9), json!(15));
    assert_eq!(what_it_lacks(&values), [None, None]);
}

#[test]
fn t_tools_23_equal_components_get_the_model_as_well_when_asked() {
    let bench = Bench::new();
    let circuit = supply(&bench);
    let from_text = json!({ "type": "text", "text": HALF });
    let arguments = json!({ "circuit": circuit, "components": ["U1"], "and_alike": true, "model": from_text });
    let given = bench.change("add_simulation_model", arguments);
    assert_eq!(given["components"], json!(["U1", "U2"]));
    let shown = models(&bench, &circuit);
    assert_eq!((&shown["total"], &shown["left_out"]), (&json!(1), &json!([])));
    let expected = json!({
        "id": given["model"],
        "name": "HALF",
        "origin": "file",
        "pins": ["GND", "VI", "VO"],
        "components": ["U1", "U2"],
        "entry": "HALF",
        "file": null,
        "values": {},
    });
    assert_eq!(shown["models"], json!([expected]));

    let named = json!({ "type": "simulation_model", "id": given["model"] });
    bench.change("rename_item", json!({ "item": named, "name": "Half" }));
    assert_eq!(models(&bench, &circuit)["models"][0]["name"], "Half");
    let in_use = bench.refused("delete_item", json!({ "item": named }));
    assert!(in_use.code == "IN_USE" && in_use.message.contains("U1"), "{in_use}");
    let away = json!([{ "type": "set_simulation", "components": ["U1"], "simulation": "left_out" }]);
    bench.change("edit_circuit", json!({ "circuit": circuit, "edits": away }));
    let left = models(&bench, &circuit);
    assert_eq!((&left["models"][0]["components"], &left["left_out"]), (&json!(["U2"]), &json!([])), "it is meant");
    let by_value = json!([{ "type": "set_simulation", "components": ["U1", "U2"], "simulation": "by_value" }]);
    bench.change("edit_circuit", json!({ "circuit": circuit, "edits": by_value }));
    let left_out = &models(&bench, &circuit)["left_out"];
    let missing = |reference: &str| json!({ "reference": reference, "reason": "no_model" });
    assert_eq!(left_out, &json!({ "total": 2, "first": [missing("U1"), missing("U2")] }));
    bench.change("delete_item", json!({ "item": named }));
    assert_eq!(models(&bench, &circuit)["models"], json!([]));
}

#[test]
fn t_tools_23_a_refusal_says_what_to_correct() {
    let bench = Bench::new();
    bench.repository.add_external("models/digital.lib", DIGITAL);
    let circuit = supply(&bench);
    let add = |components: Value, model: Value| json!({ "circuit": circuit, "components": components, "model": model });
    let text = |text: &str| json!({ "type": "text", "text": text });
    let from_file = json!({ "type": "file", "path": "models/digital.lib" });
    for model in [from_file, text(DIGITAL)] {
        let refused = bench.refused("add_simulation_model", add(json!(["U1"]), model));
        assert_eq!(refused.code, "MODEL_REFUSED");
        assert_eq!((&refused.details["model"], &refused.details["line"]), (&json!("HALF"), &json!(3)), "{refused}");
        assert!(refused.details["statement"].as_str().unwrap().starts_with("u1 buf"), "{refused}");
        assert!(refused.message.contains("data_sheet"), "{refused}");
    }

    let numbered = "* 1 GND, 2 in, 3 out\n.subckt HALF 1 2 3\ne1 3 1 2 1 0.5\n.ends HALF\n";
    let unclear = bench.refused("add_simulation_model", add(json!(["U1"]), text(numbered)));
    assert_eq!((&*unclear.code, &unclear.details["model_pins"]), ("PINS_UNMATCHED", &json!(["1", "2", "3"])));
    assert_eq!(unclear.details["component_pins"][1], json!({ "number": "2", "name": "VO" }));
    assert_eq!(unclear.details["notes"], json!(["1 GND, 2 in, 3 out"]));
    assert!(unclear.message.contains("`pins`"), "{unclear}");
    let mut stated = add(json!(["U1"]), text(numbered));
    stated["pins"] = json!([{ "1": "1", "2": "3", "3": "2" }]);
    assert_eq!(bench.change("add_simulation_model", stated)["components"], json!(["U1"]));

    let unknown = bench.refused("add_simulation_model", add(json!(["U1", "U7"]), text(HALF)));
    assert!(unknown.code == "NOT_FOUND" && unknown.message.contains("U7"), "{unknown}");
    let outside = json!({ "type": "file", "path": "../half.lib" });
    let outside = bench.refused("add_simulation_model", add(json!(["U1"]), outside));
    assert_eq!(outside.code, "PATH_OUTSIDE_PROJECT");
    let mut stale = add(json!(["U1"]), text(HALF));
    stale["base_revision"] = json!(bench.revision() - 1);
    assert_eq!(bench.call("add_simulation_model", stale).unwrap_err().code, "STALE_REVISION");
}
