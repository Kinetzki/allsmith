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

/// 10 kΩ from `VIN` to `OUT`, and as much from there to `GND`.
pub fn halved(agent: &mut Agent) -> Value {
    let circuit = agent.change("add_circuit", json!({ "name": "Divider" }))["circuit"].clone();
    let resistor = |reference: &str| json!({ "symbol": "Device:R", "reference": reference, "value": "10k" });
    let edits = json!([
        { "type": "add_components", "components": [resistor("R1"), resistor("R2")] },
        { "type": "connect", "net": "VIN", "pins": ["R1.1"] },
        { "type": "connect", "net": "OUT", "pins": ["R1.2", "R2.1"] },
        { "type": "connect", "net": "GND", "pins": ["R2.2"] },
    ]);
    agent.change("edit_circuit", json!({ "circuit": circuit, "edits": edits }));
    circuit
}

/// This many resistors in a row from `VIN` to `N1`, `N2` and so on, with a capacitor from each of these nets to `GND`.
pub fn ladder(agent: &mut Agent, steps: usize) -> Value {
    let circuit = agent.change("add_circuit", json!({ "name": "Ladder" }))["circuit"].clone();
    let part = |kind: &str, number: usize, value: &str| json!({ "symbol": format!("Device:{kind}"), "reference": format!("{kind}{number}"), "value": value });
    let parts = (1..=steps).flat_map(|number| [part("R", number, "1k"), part("C", number, "1n")]);
    let mut edits = vec![
        json!({ "type": "add_components", "components": parts.collect::<Vec<_>>() }),
        json!({ "type": "connect", "net": "VIN", "pins": ["R1.1"] }),
        json!({ "type": "connect", "net": "GND", "pins": (1..=steps).map(|n| format!("C{n}.2")).collect::<Vec<_>>() }),
    ];
    edits.extend((1..=steps).map(|number| {
        let mut pins = vec![format!("R{number}.2"), format!("C{number}.1")];
        pins.extend((number < steps).then(|| format!("R{}.1", number + 1)));
        json!({ "type": "connect", "net": format!("N{number}"), "pins": pins })
    }));
    agent.change("edit_circuit", json!({ "circuit": circuit, "edits": edits }));
    circuit
}

/// 5 V are switched on for 1 s, with steps of the same length.
pub fn in_steps(count: u32) -> Value {
    let calculation =
        json!({ "type": "over_time", "duration": 1, "start": "from_zero", "largest_step": 1.0 / f64::from(count) });
    json!({ "sources": [supply()], "calculation": calculation })
}

/// 5 V at `VIN`.
pub fn supply() -> Value {
    json!({ "name": "supply", "plus": { "net": "VIN" }, "gives": { "voltage": { "type": "constant", "value": 5 } } })
}

/// 1 ms after 5 V are switched on. That is as long as the filter takes for 63 % of them.
pub fn simulate(agent: &mut Agent, circuit: &Value) -> Value {
    let setup = json!({
        "sources": [supply()],
        "calculation": { "type": "over_time", "duration": 0.005, "start": "from_zero" },
        "measurements": [{
            "name": "charged",
            "of": { "voltage": { "plus": { "net": "OUT" } } },
            "value": { "type": "at_time", "time": 0.001 },
            "at_least": 3,
        }],
    });
    agent.read("simulate_circuit", json!({ "circuit": circuit, "test_setup": setup }))
}

/// 5 V · (1 − 1/e).
pub fn assert_is_charged(simulated: &Value) {
    let measured = &simulated["measurements"][0];
    let volts = measured["value"].as_f64().unwrap_or_else(|| panic!("{simulated}"));
    assert_eq!((&measured["name"], &measured["unit"]), (&json!("charged"), &json!("V")));
    assert_eq!(measured["passed"], true);
    assert!((volts - 3.1606).abs() < 0.005, "{volts} V");
}
