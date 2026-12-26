//! A resistor and a capacitor of the library, made and simulated by an agent.

use serde_json::{Value, json};

use super::agent::Agent;

/// 1 kΩ from `VIN` to `OUT` and 1 µF from there to `GND`.
pub fn rc_filter(agent: &mut Agent) -> Value {
    let circuit = agent.change("add_circuit", json!({ "name": "Filter" }))["circuit"].clone();
    let edits = json!([
        { "type": "add_components", "components": [
            { "symbol": "Device:R", "reference": "R1", "value": "1k" },
            { "symbol": "Device:C", "reference": "C1", "value": "1u" },
        ] },
        { "type": "connect", "net": "VIN", "pins": ["R1.1"] },
        { "type": "connect", "net": "OUT", "pins": ["R1.2", "C1.1"] },
        { "type": "connect", "net": "GND", "pins": ["C1.2"] },
    ]);
    agent.change("edit_circuit", json!({ "circuit": circuit, "edits": edits }));
    circuit
}

/// 1 ms after 5 V are switched on. That is as long as the filter takes for 63 % of them.
pub fn simulate(agent: &mut Agent, circuit: &Value) -> Value {
    let setup = json!({
        "sources": [{ "name": "supply", "plus": { "net": "VIN" }, "gives": { "type": "constant_voltage", "volts": 5 } }],
        "calculation": { "type": "over_time", "duration": 0.005, "start": "from_zero" },
        "measurements": [{ "name": "charged", "plus": { "net": "OUT" }, "value": { "type": "at_time", "time": 0.001 } }],
    });
    agent.read("simulate_circuit", json!({ "circuit": circuit, "test_setup": setup }))
}

/// 5 V · (1 − 1/e).
pub fn assert_is_charged(simulated: &Value) {
    let measured = &simulated["measurements"][0];
    let volts = measured["volts"].as_f64().unwrap_or_else(|| panic!("{simulated}"));
    assert_eq!(measured["name"], "charged");
    assert!((volts - 3.1606).abs() < 0.005, "{volts} V");
}
