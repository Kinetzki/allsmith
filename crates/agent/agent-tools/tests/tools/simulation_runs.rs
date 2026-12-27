//! Simulations that take several runs, as an agent sees them.

use allsmith_agent_tools::ToolError;
use allsmith_simulator_client::{SimulatorProgram, testing::FakeSimulator};
use serde_json::{Value, json};

use crate::{
    electronics::{TwoResistors, two_resistors},
    support::Bench,
};

/// 5 V over two resistors of 10 kΩ.
fn divided(bench: &Bench) -> Value {
    let TwoResistors { circuit, .. } = two_resistors(bench);
    let ends = json!([
        { "type": "connect", "net": "VIN", "pins": ["R1.1"] },
        { "type": "connect", "net": "GND", "pins": ["R2.2"] },
    ]);
    bench.change("edit_circuit", json!({ "circuit": circuit, "edits": ends }));
    circuit
}

fn simulate(bench: &Bench, circuit: &Value, variation: Value, measurements: usize) -> Value {
    let supply = json!({ "voltage": { "type": "constant", "value": 5 } });
    let measurement = |index: usize| {
        let of = json!({ "voltage": { "plus": { "net": "MID" } } });
        json!({ "name": format!("middle {index}"), "of": of, "value": { "type": "at_rest" }, "at_least": 2.4 })
    };
    let setup = json!({
        "sources": [{ "name": "supply", "plus": { "net": "VIN" }, "gives": supply }],
        "calculation": { "type": "at_rest" },
        "measurements": (1..=measurements).map(measurement).collect::<Vec<_>>(),
        "variation": variation,
    });
    bench.call("simulate_circuit", json!({ "circuit": circuit, "test_setup": setup })).unwrap()
}

fn sweep(ohms: Value) -> Value {
    json!({ "type": "sweep", "of": { "component": "R1" }, "values": ohms })
}

#[test]
fn an_agent_learns_what_tolerances_do_to_a_measurement() {
    let bench = Bench::simulated_by(SimulatorProgram::beside_current_exe().unwrap());
    let circuit = divided(&bench);
    let variation = json!({ "type": "tolerances", "way": { "type": "extremes" }, "of": { "resistors": 1 } });
    let done = simulate(&bench, &circuit, variation, 1);
    let spread = json!({
        "lowest": { "value": 2.475, "run": 4 },
        "highest": { "value": 2.525, "run": 5 },
        "as_drawn": 2.5,
        "passed": 5,
        "without_value": 0,
    });
    let expected = json!([{ "name": "middle 1", "spread": spread, "unit": "V", "at_least": 2.4, "passed": true }]);
    assert_eq!(done["measurements"], expected);
    let influences = json!([[{ "part": "R1", "change": -0.01244 }, { "part": "R2", "change": 0.01244 }]]);
    let tolerances = json!({ "with": 2, "without": 0, "unreadable": [], "influences": influences });
    assert_eq!(done["runs"], json!({ "done": 5, "of": 5, "failed": 0, "failures": [], "tolerances": tolerances }));

    let read = |more: Value| -> Result<Value, ToolError> {
        let mut arguments = json!({ "job": done["job"], "nets": ["MID"] });
        arguments.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        bench.call("get_simulation", arguments)
    };
    let curves = |more: Value| -> Vec<(Value, Value)> {
        let shown = read(more).unwrap();
        shown["curves"].as_array().unwrap().iter().map(|curve| (curve["run"].clone(), curve["value"].clone())).collect()
    };
    let at = |run: usize, volts: f64| (json!(run), json!(volts));
    assert_eq!(curves(json!({})), [at(1, 2.5), at(4, 2.475), at(5, 2.525)]);
    assert_eq!(curves(json!({ "runs": [5] })), [at(5, 2.525)]);
    let gone = read(json!({ "runs": [2] })).unwrap_err();
    assert!(gone.code == "NOT_FOUND" && gone.message.contains("run 2 has no curves"), "{gone}");
}

#[test]
fn a_sweep_shows_what_each_value_leads_to_as_far_as_it_fits() {
    let bench = Bench::simulated_by(FakeSimulator::at_rest(&[2.512_34, 5.0]));
    let circuit = divided(&bench);
    let done = simulate(&bench, &circuit, sweep(json!({ "list": [1000, 2000] })), 1);
    let at = |run: usize, ohms: f64| json!({ "run": run, "value": ohms, "measured": [2.51234] });
    assert_eq!((&done["runs"]["name"], &done["runs"]["unit"]), (&json!("R1"), &json!("Ω")));
    assert_eq!(done["runs"]["values"], json!([at(1, 1000.0), at(2, 2000.0)]));
    assert_eq!(done["runs"].get("values_not_shown"), None);

    let done = simulate(&bench, &circuit, sweep(json!({ "range": { "from": 1000, "to": 50_000, "count": 50 } })), 100);
    let size = done.to_string().len();
    assert!(size < 40_000, "{size}");
    let shown = done["runs"]["values"].as_array().unwrap();
    assert!(!shown.is_empty() && shown.len() < 50 && shown[0]["measured"].as_array().unwrap().len() == 100);
    assert_eq!(done["runs"]["values_not_shown"], 50 - shown.len());
}
