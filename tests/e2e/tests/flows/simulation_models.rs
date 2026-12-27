//! Components with models, from values of a data sheet and from files.

use std::{fs, sync::Arc, time::Duration};

use allsmith_doc_model::{CircuitId, Command, TestSetupId};
use allsmith_electronics_model::{Circuit, CircuitEdit, ModelOrigin, Page, PageId, SavedSetup};
use allsmith_session::{Actor, HostMode, ModelRequest, Session};
use allsmith_simulation_jobs::{Setup, SimulationJobs, SimulationRequest, SimulationResults};
use allsmith_simulator_client::SimulatorProgram;
use serde_json::{Value, json};

use crate::support::{agent::Agent, built, draft, open, user};

fn simulator(session: &Arc<Session>) -> SimulationJobs {
    SimulationJobs::new(Arc::clone(session), Arc::new(SimulatorProgram::beside(&built("cad-mcp"))), |_| {})
}

/// The voltages at the output that the window shows, now and in grey, and whether it calls them outdated.
fn shown(simulations: &SimulationJobs, circuit: CircuitId, setup: TestSetupId) -> (Option<f64>, Option<f64>, bool) {
    let SimulationResults { latest, before, is_outdated } = simulations.results(circuit, setup).unwrap();
    let [now, before] =
        [latest, before].map(|report| report.map(|report| json!(report)["measurements"][0]["value"].as_f64().unwrap()));
    (now, before, is_outdated)
}

#[test]
fn t_e2e_21_a_user_alone_simulates_a_transistor_and_compares_with_the_run_before() {
    let folder = tempfile::tempdir().unwrap();
    let session = Arc::new(open(folder.path(), HostMode::App));
    let circuit = CircuitId::new();
    let empty = Circuit::new(circuit, "Amplifier", vec![Arc::new(Page::new(PageId::new(), "Page 1"))]);
    user(&session, vec![Command::AddCircuit { circuit: Arc::new(empty) }]).unwrap();
    // 10 µA into the base, which the transistor makes a hundred times as large.
    let components = json!([
        { "symbol": "Transistor_BJT:BC847", "reference": "Q1", "value": "BC847" },
        { "symbol": "Device:R", "reference": "R1", "value": "5k" },
        { "symbol": "Device:R", "reference": "R2", "value": "940k" },
    ]);
    let connect = |net: &str, pins: Value| json!({ "type": "connect", "net": net, "pins": pins });
    let steps = json!([
        { "type": "add_components", "components": components },
        connect("VCC", json!(["R1.1", "R2.1"])),
        connect("OUT", json!(["R1.2", "Q1.3"])),
        connect("BASE", json!(["R2.2", "Q1.1"])),
        connect("GND", json!(["Q1.2"])),
    ]);
    draft(&session, circuit, steps);

    let q1 = session.snapshot().project.circuits[0].by_reference("Q1").unwrap().id;
    let (kind, polarity) = ("bipolar_transistor", "npn");
    let values = json!({ "kind": kind, "polarity": polarity, "gain": 100, "collector_current": 0.001, "base_emitter_voltage": 0.6 });
    let source = serde_json::from_value(json!({ "type": "data_sheet", "values": values })).unwrap();
    let (actor, base_revision, pins) = (Actor::User, None, None);
    let request = ModelRequest { actor, base_revision, circuit, components: vec![q1], and_alike: false, source, pins };
    session.give_simulation_model(request).unwrap();
    let output = json!({ "voltage": { "plus": { "net": "OUT" } } });
    let supply = json!({ "voltage": { "type": "constant", "value": 10 } });
    let test_setup = json!({
        "id": TestSetupId::new(),
        "name": "At 10 V",
        "setup": {
            "sources": [{ "name": "supply", "plus": { "net": "VCC" }, "gives": supply }],
            "calculation": { "type": "at_rest" },
            "measurements": [{ "name": "output", "of": output, "value": { "type": "at_rest" } }],
        },
    });
    let test_setup: SavedSetup = serde_json::from_value(test_setup).unwrap();
    let setup = test_setup.id;
    let edits = vec![CircuitEdit::SetTestSetup { test_setup }];
    user(&session, vec![Command::EditCircuit { circuit, edits }]).unwrap();

    let simulations = simulator(&session);
    let run = || {
        let request = SimulationRequest { actor: Actor::User, circuit, setup: Setup::Saved(setup) };
        let job = simulations.start(request).unwrap().job;
        assert!(simulations.wait(job, Duration::from_secs(60)).unwrap().state.is_over());
    };
    run();
    let (Some(first), None, false) = shown(&simulations, circuit, setup) else { panic!("one result, up to date") };
    assert!((first - 5.0).abs() < 0.05, "1 mA through 5 kΩ: {first} V");
    draft(&session, circuit, json!([{ "type": "change_component", "component": "R1", "value": "1k" }]));
    assert_eq!(shown(&simulations, circuit, setup), (Some(first), None, true));
    run();
    let (Some(second), Some(before), false) = shown(&simulations, circuit, setup) else { panic!("two results") };
    assert!((second - 9.0).abs() < 0.1, "1 mA through 1 kΩ: {second} V");
    assert_eq!(before, first);

    session.save().unwrap();
    let project = session.snapshot().project.clone();
    drop((simulations, session));
    let session = Arc::new(open(folder.path(), HostMode::App));
    let opened = session.snapshot().project.clone();
    assert_eq!((&opened.circuits, &opened.simulation_models), (&project.circuits, &project.simulation_models));
    assert_eq!(opened.circuits[0].test_setups[0].id, setup);
    let origins: Vec<_> = opened.simulation_models.iter().map(|model| model.behavior.origin()).collect();
    assert_eq!(origins, [ModelOrigin::Generic, ModelOrigin::DataSheet], "the library's own one stays, unused");
    assert_eq!(shown(&simulator(&session), circuit, setup), (None, None, false));
}

// The models below behave like some of manufacturers with which the simulator alone is wrong and says nothing (F54,
// F55).

const SATURATION_CURRENT: f64 = 2.0198e-16;
const SERIES_RESISTANCE: f64 = 0.08126;
/// The emission coefficient times the thermal voltage at 298 K.
const SLOPE: f64 = 1.033 * 0.025_679_8;

/// Conducts by a formula, whose exponent is far above 14 at a few amperes.
fn diode() -> String {
    format!(
        "\
.SUBCKT SiC A K PARAMS: Is={SATURATION_CURRENT:e} Rs={SERIES_RESISTANCE}
G1 A j VALUE={{Is*(exp(V(A,j)/{SLOPE:e})-1)}}
R1 j K {{Rs}}
C1 A K 300p
.ENDS
"
    )
}

/// Goes on because its input rises. At rest it can just as well stay off.
const REGULATOR: &str = "\
.subckt REG GND IN OUT
C1 IN rising 10n
R1 rising GND 10k
E1 wanted GND VALUE={0.5+0.5*tanh(10*(V(rising,GND)+V(on,GND)-0.5))}
R2 wanted on 1k
C2 on GND 1n
E2 inside GND VALUE={V(on,GND)*MIN(3.3,V(IN,GND)-0.2)}
R3 inside OUT 0.1
.ends REG
";

/// Amplifies so much that the simulator gives up looking for the state at rest, and takes one on the way there for it.
const OP_AMP: &str = "\
.subckt AMP INP INN VCC VEE OUT
E1 fast VEE VALUE={LIMIT(1e9*V(INP,INN),0,V(VCC,VEE))}
R1 fast slow 100k
C1 slow VEE 1n
E2 inside VEE VALUE={V(slow,VEE)}
R2 inside OUT 50
.ends AMP
";

/// A symbol of the library, its reference and its value.
type Part = (&'static str, &'static str, &'static str);

struct Bench {
    parts: Vec<Part>,
    nets: Vec<(&'static str, Vec<&'static str>)>,
    /// What each net of a source gets.
    sources: Vec<(&'static str, Value)>,
    model: Value,
}

/// The voltage at `OUT` at rest, and how that was found.
fn output(agent: &mut Agent, name: &str, bench: Bench) -> (f64, Value) {
    let Bench { parts, nets, sources, model } = bench;
    let circuit = agent.change("add_circuit", json!({ "name": name }))["circuit"].clone();
    let component =
        |(symbol, reference, value): &Part| json!({ "symbol": symbol, "reference": reference, "value": value });
    let mut edits =
        vec![json!({ "type": "add_components", "components": parts.iter().map(component).collect::<Vec<_>>() })];
    edits.extend(nets.iter().map(|(net, pins)| json!({ "type": "connect", "net": net, "pins": pins })));
    agent.change("edit_circuit", json!({ "circuit": circuit, "edits": edits }));
    agent.change("add_simulation_model", json!({ "circuit": circuit, "components": [parts[0].1], "model": model }));
    let source = |(net, gives): &(&str, Value)| json!({ "name": net, "plus": { "net": net }, "gives": gives });
    let setup = json!({
        "sources": sources.iter().map(source).collect::<Vec<_>>(),
        "calculation": { "type": "at_rest" },
        "measurements": [{ "name": "output", "of": { "voltage": { "plus": { "net": "OUT" } } }, "value": { "type": "at_rest" } }],
    });
    let simulated = agent.read("simulate_circuit", json!({ "circuit": circuit, "test_setup": setup }));
    let volts = simulated["measurements"][0]["value"].as_f64().unwrap_or_else(|| panic!("{name}: {simulated}"));
    (volts, simulated["at_rest"].clone())
}

#[test]
fn t_e2e_28_the_state_at_rest_is_right_where_the_simulator_alone_is_wrong() {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join("sic.lib"), diode()).unwrap();
    let mut agent = Agent::start(folder.path());
    let text = |text: &str| json!({ "type": "text", "text": text });
    let volts = |volts: f64| json!({ "voltage": { "type": "constant", "value": volts } });

    let amperes = 6.0;
    let expected = SLOPE * (amperes / SATURATION_CURRENT + 1.0).ln() + SERIES_RESISTANCE * amperes;
    let conducting = Bench {
        parts: vec![("Device:D", "D1", "SiC")],
        nets: vec![("OUT", vec!["D1.2"]), ("GND", vec!["D1.1"])],
        sources: vec![("OUT", json!({ "current": { "type": "constant", "value": amperes } }))],
        model: json!({ "type": "file", "path": "sic.lib" }),
    };
    let regulating = Bench {
        parts: vec![("Regulator_Linear:AMS1117-3.3", "U1", "REG"), ("Device:R", "R1", "1k")],
        nets: vec![("IN", vec!["U1.3"]), ("OUT", vec!["U1.2", "R1.1"]), ("GND", vec!["U1.1", "R1.2"])],
        sources: vec![("IN", volts(5.0))],
        model: text(REGULATOR),
    };
    let amplifying = Bench {
        parts: vec![
            ("Amplifier_Operational:OPA333xxDBV", "U1", "AMP"),
            ("Device:R", "R1", "9k"),
            ("Device:R", "R2", "1k"),
        ],
        nets: vec![
            ("IN", vec!["U1.3"]),
            ("VCC", vec!["U1.5"]),
            ("OUT", vec!["U1.1", "R1.1"]),
            ("HALF", vec!["U1.4", "R1.2", "R2.1"]),
            ("GND", vec!["U1.2", "R2.2"]),
        ],
        sources: vec![("IN", volts(0.1)), ("VCC", volts(5.0))],
        model: text(OP_AMP),
    };
    for (name, bench, expected, way) in [
        ("Diode", conducting, expected, "only_switched_on"),
        ("Regulator", regulating, 3.3, "switched_on_instead"),
        ("Amplifier", amplifying, 1.0, "switched_on_instead"),
    ] {
        let (volts, at_rest) = output(&mut agent, name, bench);
        assert!((volts / expected - 1.0).abs() < 0.01, "{name}: {volts} V instead of {expected} V");
        assert_eq!(at_rest, way, "{name}");
    }
    agent.client.finish();
}
