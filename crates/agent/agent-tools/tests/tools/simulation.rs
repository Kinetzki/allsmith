//! The simulator, as an agent uses it.

use std::{thread, time::Duration};

use allsmith_ids::JobId;
use allsmith_simulation_jobs::JobState;
use allsmith_simulator_client::{SimulatorError, SimulatorProgram, testing::FakeSimulator};
use serde_json::{Value, json};

use crate::support::Bench;

/// 1 kΩ from `VIN` to `OUT`, 1 µF from there to `GND`, a controller at `OUT`, and a resistor that nothing else touches.
fn filter(bench: &Bench) -> Value {
    let part = |symbol: &str, reference: &str, value: &str| json!({ "symbol": format!("Device:{symbol}"), "reference": reference, "value": value });
    let parts = [part("R", "R1", "1k"), part("C", "C1", "1u"), part("R", "R2", "10k"), part("MCU", "U1", "")];
    let connect = |net: &str, pins: &[&str]| json!({ "type": "connect", "net": net, "pins": pins });
    let circuit = bench.change("add_circuit", json!({ "name": "Filter" }))["circuit"].clone();
    let edits = json!([
        { "type": "add_components", "components": parts },
        connect("VIN", &["R1.1"]),
        connect("OUT", &["R1.2", "C1.1", "U1.3"]),
        connect("GND", &["C1.2"]),
        connect("A", &["R2.1"]),
        connect("B", &["R2.2"]),
    ]);
    bench.change("edit_circuit", json!({ "circuit": circuit, "edits": edits }));
    circuit
}

/// 5 V at `VIN`, and what is there of them at `OUT` in the end.
fn at_rest() -> Value {
    json!({
        "sources": [{ "name": "supply", "plus": { "net": "VIN" }, "gives": { "type": "constant_voltage", "volts": 5 } }],
        "calculation": { "type": "at_rest" },
        "measurements": [{ "name": "output", "plus": { "net": "OUT" }, "value": { "type": "at_rest" } }],
    })
}

/// 1 ms after 5 V are switched on.
fn switched_on() -> Value {
    let mut setup = at_rest();
    setup["calculation"] = json!({ "type": "over_time", "duration": 0.005, "start": "from_zero" });
    setup["measurements"][0]["value"] = json!({ "type": "at_time", "time": 0.001 });
    setup
}

#[test]
fn t_tools_20_a_circuit_is_simulated_in_one_call() {
    let bench = Bench::simulated_by(FakeSimulator::at_rest(&[0.0, 0.0, 4.5, 5.0]));
    let circuit = filter(&bench);
    let before = bench.state();
    let done = bench.call("simulate_circuit", json!({ "circuit": circuit, "test_setup": at_rest() })).unwrap();
    assert_eq!((&done["state"], &done["circuit"]), (&json!("done"), &circuit));
    assert_eq!(done["measurements"], json!([{ "name": "output", "volts": 4.5 }]));
    let rests_on = &done["rests_on"];
    let left_out = &rests_on["left_out"]["first"][0];
    assert_eq!(
        (&left_out["reference"], &left_out["reason"], &left_out["nets"]),
        (&json!("U1"), &json!("no_model"), &json!(["OUT"]))
    );
    assert_eq!((&rests_on["zero"], &rests_on["left_out"]["total"]), (&json!("GND"), &json!(1)));
    assert_eq!(rests_on["held"], json!({ "total": 2, "first": ["A", "B"] }));
    assert_eq!((&done["revision"], bench.state()), (&json!(bench.revision()), before), "it changes nothing");
    assert_eq!(bench.call("simulate_circuit", json!({ "job": done["job"] })).unwrap(), done, "it can be read again");
}

#[test]
fn t_tools_21_a_long_simulation_is_followed_and_stopped_by_its_name() {
    let bench = Bench::simulated_by(FakeSimulator::new(|_, stop| {
        while !stop.is_set() {
            thread::sleep(Duration::from_millis(5));
        }
        Err(SimulatorError::Stopped)
    }));
    let circuit = filter(&bench);
    let simulate = |arguments: Value| bench.call("simulate_circuit", arguments);
    let started = simulate(json!({ "circuit": circuit, "test_setup": at_rest(), "wait_seconds": 0 })).unwrap();
    assert_eq!((&started["state"], started.get("measurements")), (&json!("running"), None));
    let job = &started["job"];
    assert_eq!(simulate(json!({ "job": job, "wait_seconds": 0 })).unwrap(), started);
    assert_eq!(simulate(json!({ "job": job, "stop": true })).unwrap()["state"], "stopped");
    assert_eq!(simulate(json!({ "job": job })).unwrap()["state"], "stopped");
    assert_eq!(simulate(json!({ "job": JobId::new() })).unwrap_err().code, "NOT_FOUND");
}

#[test]
fn a_call_that_cannot_work_says_what_to_correct() {
    let bench = Bench::new();
    let circuit = filter(&bench);
    let refused = |arguments: Value| bench.call("simulate_circuit", arguments).unwrap_err();
    let job = JobId::new();
    for arguments in [
        json!({}),
        json!({ "circuit": circuit }),
        json!({ "test_setup": at_rest() }),
        json!({ "circuit": circuit, "test_setup": at_rest(), "job": job }),
        json!({ "circuit": circuit, "test_setup": at_rest(), "stop": true }),
        json!({ "job": job, "wait_seconds": 41 }),
    ] {
        assert_eq!(refused(arguments.clone()).code, "INVALID_ARGS", "{arguments}");
    }

    let mut setup = at_rest();
    setup["sources"][0]["plus"] = json!({ "net": "VCC" });
    let unknown = refused(json!({ "circuit": circuit, "test_setup": setup }));
    assert_eq!((&*unknown.code, &unknown.details), ("SETUP_INVALID", &json!({ "field": "sources[0].plus" })));
    assert!(unknown.message.contains("get_circuit"), "{}", unknown.message);

    let mut setup = at_rest();
    setup["measurements"] = json!(vec![setup["measurements"][0].clone(); 101]);
    let too_many = refused(json!({ "circuit": circuit, "test_setup": setup }));
    assert!(too_many.message.contains("at most 100"), "{}", too_many.message);
}

#[test]
fn t_seam_64_an_agent_reads_the_numbers_of_the_real_simulator() {
    let bench = Bench::simulated_by(SimulatorProgram::beside_current_exe().unwrap());
    let arguments = json!({ "circuit": filter(&bench), "test_setup": switched_on(), "wait_seconds": 0 });
    let job = bench.call("simulate_circuit", arguments).unwrap()["job"].clone();
    let read = bench.call("simulate_circuit", json!({ "job": job })).unwrap();
    let id: JobId = serde_json::from_value(job).unwrap();
    let JobState::Done { measurements } = bench.simulations.wait(id, Duration::ZERO).unwrap().state else {
        panic!("{read}")
    };
    assert_eq!(read["measurements"], json!(measurements));
    let volts = read["measurements"][0]["volts"].as_f64().unwrap();
    assert!((volts - 3.1606).abs() < 0.003, "{volts}");
}
