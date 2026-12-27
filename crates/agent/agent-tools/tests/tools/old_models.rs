//! T-TOOLS-37: an agent changes the value of a component that has a simulation model.

use allsmith_simulator_client::SimulatorProgram;
use serde_json::{Value, json};

use crate::support::Bench;

const RULE: &str = "model_of_old_value";

/// The diode `D1` from `VIN` to `OUT` and the load `R1` from there to `GND`.
fn with_diode(bench: &Bench) -> Value {
    let circuit = bench.change("add_circuit", json!({ "name": "Rectifier" }))["circuit"].clone();
    let connect = |net: &str, pins: &[&str]| json!({ "type": "connect", "net": net, "pins": pins });
    let edits = json!([
        {
            "type": "add_components",
            "components": [
                { "symbol": "Device:D", "reference": "D1", "value": "1N4148" },
                { "symbol": "Device:R", "reference": "R1", "value": "1k" },
            ],
        },
        connect("VIN", &["D1.2"]),
        connect("OUT", &["D1.1", "R1.1"]),
        connect("GND", &["R1.2"]),
    ]);
    bench.change("edit_circuit", json!({ "circuit": circuit, "edits": edits }));
    circuit
}

fn give_model(bench: &Bench, circuit: &Value, name: &str) {
    let values = json!({ "kind": "diode", "forward_voltage": 0.72, "forward_current": 0.005 });
    let model = json!({ "type": "data_sheet", "name": name, "values": values });
    bench.change("add_simulation_model", json!({ "circuit": circuit, "components": ["D1"], "model": model }));
}

fn new_value(value: &str) -> Value {
    json!({ "type": "change_component", "component": "D1", "value": value })
}

/// Those that the reply names as new.
fn doubts(reply: &Value) -> Vec<&Value> {
    let new = reply["checks"][0]["new"]["first"].as_array().unwrap();
    new.iter().filter(|problem| problem["rule"] == RULE).collect()
}

fn listed(bench: &Bench, circuit: &Value) -> Value {
    let item = json!({ "type": "circuit", "id": circuit });
    bench.call("get_problems", json!({ "item": item, "rule": RULE })).unwrap()["problems"].clone()
}

/// What a result says about models that were chosen for another value.
fn old_models(bench: &Bench, circuit: &Value) -> Value {
    let supply = json!({ "type": "constant", "value": 5 });
    let setup = json!({
        "sources": [{ "name": "supply", "plus": { "net": "VIN" }, "gives": { "voltage": supply } }],
        "calculation": { "type": "at_rest" },
    });
    let result = bench.call("simulate_circuit", json!({ "circuit": circuit, "test_setup": setup })).unwrap();
    assert_eq!(result["state"], "done", "{result}");
    result["rests_on"]["old_models"].clone()
}

#[test]
fn t_tools_37_the_reply_to_another_value_doubts_the_model_and_so_does_a_result() {
    let bench = Bench::simulated_by(SimulatorProgram::beside_current_exe().unwrap());
    let circuit = with_diode(&bench);
    give_model(&bench, &circuit, "Fast diode");
    assert_eq!(old_models(&bench, &circuit), json!([]));

    let changed = bench.change("edit_circuit", json!({ "circuit": circuit, "edits": [new_value("SS34")] }));
    let [doubt] = doubts(&changed)[..] else { panic!("{changed}") };
    let text = "D1 has the value SS34, but its simulation model Fast diode was chosen for 1N4148";
    assert_eq!((&doubt["text"], &doubt["severity"]), (&json!(text), &json!("warning")));
    assert_eq!(listed(&bench, &circuit)[0]["text"], text);
    let expected = json!({
        "component": bench.snapshot().project.circuits[0].by_reference("D1").unwrap().id,
        "reference": "D1",
        "model": "Fast diode",
        "for_value": "1N4148",
        "value": "SS34",
    });
    assert_eq!(old_models(&bench, &circuit), json!({ "total": 1, "first": [expected] }));

    give_model(&bench, &circuit, "Fast diode");
    assert_eq!(listed(&bench, &circuit), json!([]), "the agent means it");
    assert_eq!(old_models(&bench, &circuit), json!([]));
    assert_eq!(bench.snapshot().project.simulation_models.len(), 1, "it is still the same model");
}

#[test]
fn t_tools_37_nothing_is_doubted_when_model_and_value_change_together() {
    let bench = Bench::new();
    let circuit = with_diode(&bench);
    give_model(&bench, &circuit, "SS34");
    let changed = bench.change("edit_circuit", json!({ "circuit": circuit, "edits": [new_value("ss34")] }));
    assert_eq!(doubts(&changed), [&Value::Null; 0], "the model came first, and is called like the new value");

    let without = json!({ "type": "set_simulation", "components": ["D1"], "simulation": "left_out" });
    let edits = json!([new_value("BAT54"), without]);
    let changed = bench.change("edit_circuit", json!({ "circuit": circuit, "edits": edits }));
    assert_eq!(doubts(&changed), [&Value::Null; 0], "both in one call");
    assert_eq!(listed(&bench, &circuit), json!([]));
}
