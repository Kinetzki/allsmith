//! Which runs a test setup leads to. What they would measure is calculated here.

mod sweeps;
mod tolerances;

use allsmith_electronics_model::{ComponentId, Passive, TestSetup};
use allsmith_run_planner::{Measurements, Plan, plan};
use allsmith_simulation_state::{Changes, PartValue};
use serde_json::{Value, json};

/// Two resistors of 10 kΩ and a capacitor of 100 nF.
fn parts() -> Vec<PartValue> {
    let part = |reference: &str, kind, value| PartValue {
        component: ComponentId::new(),
        reference: reference.into(),
        kind,
        value,
        tolerance: None,
    };
    let resistor = |reference| part(reference, Passive::Resistor, 10_000.0);
    vec![resistor("R1"), resistor("R2"), part("C1", Passive::Capacitor, 1e-7)]
}

/// 5 V, a sine, and a load, with a measurement for each name.
fn setup(variation: Value, measurements: &[&str]) -> TestSetup {
    let source =
        |name: &str, signal: Value| json!({ "name": name, "plus": { "net": name }, "gives": { "voltage": signal } });
    let measurement = |name: &&str| json!({ "name": name, "of": { "voltage": { "plus": { "net": "MID" } } }, "value": { "type": "at_rest" } });
    let sine = json!({ "type": "sine", "offset": 0, "amplitude": 1, "frequency": 50 });
    let setup = json!({
        "sources": [source("wave", sine), source("supply", json!({ "type": "constant", "value": 5 }))],
        "calculation": { "type": "at_rest" },
        "measurements": measurements.iter().map(measurement).collect::<Vec<_>>(),
        "variation": variation,
    });
    serde_json::from_value(setup).expect("this is a test setup")
}

/// All runs with what they have measured.
fn carried_out(plan: &Plan, measure: impl Fn(&Changes) -> Measurements) -> (Vec<Changes>, Vec<Measurements>) {
    let (mut runs, mut measured) = (Vec::new(), Vec::new());
    while let Some(changes) = plan.next(&measured) {
        assert!(runs.len() < 2_000, "it never ends");
        measured.push(measure(&changes));
        runs.push(changes);
    }
    assert_eq!(plan.count(&measured), runs.len(), "this many were announced");
    (runs, measured)
}

fn runs(setup: &TestSetup, parts: &[PartValue]) -> Vec<Changes> {
    let plan = plan(setup, parts).unwrap();
    let measurements = setup.measurements.len();
    assert_eq!(plan.count(&[]), carried_out(&plan, |_| vec![Some(1.0); measurements]).0.len());
    carried_out(&plan, |_| vec![Some(1.0); measurements]).0
}
