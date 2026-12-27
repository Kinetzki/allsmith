//! The simulator, as an agent uses it.

use std::time::{Duration, Instant};

use allsmith_ids::JobId;
use allsmith_simulation_jobs::JobState;
use allsmith_simulator_client::{
    Run, SimulatorProgram,
    testing::{FakeSimulator, switched_on as through_time},
};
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
        "sources": [
            { "name": "supply", "plus": { "net": "VIN" }, "gives": { "voltage": { "type": "constant", "value": 5 } } },
        ],
        "calculation": { "type": "at_rest" },
        "measurements": [
            { "name": "output", "of": { "voltage": { "plus": { "net": "OUT" } } }, "value": { "type": "at_rest" } },
        ],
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
    let mut setup = at_rest();
    setup["measurements"][0]["at_least"] = json!(4.5);
    let mut lost = setup["measurements"][0].clone();
    (lost["name"], lost["of"]) = (json!("lost"), json!({ "voltage": { "plus": { "pin": "R2.1" } } }));
    setup["measurements"].as_array_mut().unwrap().push(lost);
    let done = bench.call("simulate_circuit", json!({ "circuit": circuit, "test_setup": setup })).unwrap();
    assert_eq!((&done["state"], &done["circuit"]), (&json!("done"), &circuit));
    assert_eq!(done.get("less_exact"), None);
    assert_eq!(
        done["measurements"],
        json!([
            { "name": "output", "value": 4.5, "unit": "V", "at_least": 4.5, "passed": true, "without": ["U1"] },
            { "name": "lost", "no_value": "net_is_held", "unit": "V", "at_least": 4.5, "passed": false },
        ])
    );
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
fn t_simjob_18_an_agent_is_told_that_a_result_is_less_exact() {
    let bench = Bench::simulated_by(FakeSimulator::new(|circuit, _| {
        if circuit.contains("chgtol") {
            let volts = [0.0, 0.0, 3.0, 5.0].map(|volts| [volts, volts]);
            return Ok(Run { result: Some(through_time(&volts)), log: String::new() });
        }
        let log = "doAnalyses: TRAN:  Timestep too small; time = 1e-3, timestep = 1.25e-19: trouble with node \"n3\"\n";
        Ok(Run { result: None, log: log.into() })
    }));
    let arguments = json!({ "circuit": filter(&bench), "test_setup": switched_on() });
    let done = bench.call("simulate_circuit", arguments).unwrap();
    assert_eq!((&done["measurements"][0]["value"], &done["less_exact"]), (&json!(3.0), &json!(1)));
}

#[test]
fn t_tools_21_a_long_simulation_is_followed_and_stopped_by_its_name() {
    let bench = Bench::simulated_by(FakeSimulator::endless());
    let circuit = filter(&bench);
    let simulate = |arguments: Value| bench.call("simulate_circuit", arguments);
    let started = simulate(json!({ "circuit": circuit, "test_setup": at_rest(), "wait_seconds": 0 })).unwrap();
    assert_eq!((&started["state"], started.get("measurements")), (&json!("running"), None));
    let job = &started["job"];
    assert_eq!(simulate(json!({ "job": job, "wait_seconds": 0 })).unwrap(), started);
    let second = simulate(json!({ "circuit": circuit, "test_setup": at_rest(), "wait_seconds": 0 })).unwrap();
    assert_eq!(second["state"], "waiting");
    let begun = Instant::now();
    let cut_off = simulate(json!({ "job": job, "wait_seconds": 1 })).unwrap();
    assert_eq!((&cut_off["state"], begun.elapsed().as_secs()), (&json!("running"), 1));
    let stopped = simulate(json!({ "job": job, "stop": true })).unwrap();
    assert_eq!((&stopped["state"], &stopped["why"]), (&json!("stopped"), &json!("asked")));
    assert_eq!(simulate(json!({ "job": job })).unwrap(), stopped);
    assert_eq!(simulate(json!({ "job": second["job"], "stop": true })).unwrap()["state"], "stopped");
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
    let JobState::Done { measurements, .. } = bench.simulations.wait(id, Duration::ZERO).unwrap().state else {
        panic!("{read}")
    };
    assert_eq!(read["measurements"], json!(measurements));
    let volts = read["measurements"][0]["value"].as_f64().unwrap();
    assert!((volts - 3.1606).abs() < 0.003, "{volts}");
}

fn over_a_second(currents: &[&str]) -> Value {
    let mut setup = at_rest();
    setup["calculation"] = json!({ "type": "over_time", "duration": 1 });
    setup["measurements"] = json!([]);
    setup["currents"] = json!(currents);
    setup
}

#[test]
fn t_tools_22_chosen_curves_come_with_few_points_and_the_rest_is_named() {
    // As many resistors in a row, so that there are as many nets besides GND.
    const NETS: usize = 300;
    let bench = Bench::simulated_by(FakeSimulator::over_time(NETS, 50_000));
    let circuit = bench.change("add_circuit", json!({ "name": "Row" }))["circuit"].clone();
    let part = |number| json!({ "symbol": "Device:R", "reference": format!("R{number}"), "value": "1k" });
    let parts: Vec<Value> = (1..=NETS).map(part).collect();
    let net = |number: usize| if number > NETS { "GND".to_owned() } else { format!("N{number:03}") };
    let connect = |number: usize, pins: Vec<String>| json!({ "type": "connect", "net": net(number), "pins": pins });
    let mut edits = vec![json!({ "type": "add_components", "components": parts }), connect(1, vec!["R1.1".into()])];
    edits.extend(
        (1..NETS).map(|number| connect(number + 1, vec![format!("R{number}.2"), format!("R{}.1", number + 1)])),
    );
    edits.push(connect(NETS + 1, vec![format!("R{NETS}.2")]));
    bench.change("edit_circuit", json!({ "circuit": circuit, "edits": edits }));
    let mut setup = over_a_second(&[]);
    setup["sources"][0]["plus"] = json!({ "net": "N001" });
    let job =
        bench.call("simulate_circuit", json!({ "circuit": circuit, "test_setup": setup })).unwrap()["job"].clone();

    let get = |more: Value| {
        let mut arguments = json!({ "job": job });
        more.as_object().unwrap().iter().for_each(|(name, value)| arguments[name] = value.clone());
        bench.call("get_simulation", arguments)
    };
    let all = get(json!({})).unwrap();
    assert!(all.to_string().len() < 45_000, "{}", all.to_string().len());
    let shown = all["curves"].as_array().unwrap();
    assert!(shown.len() >= 3 && shown.iter().all(|curve| curve["points"].as_array().unwrap().len() <= 200));
    assert_eq!(all["not_shown"]["total"], json!(NETS - shown.len()));
    assert_eq!(all["not_shown"]["first"][0], json!({ "net": net(shown.len() + 1), "unit": "V" }));

    let two = get(json!({ "nets": ["N002", "N001"], "from": 0.25, "to": 0.5, "points": 20 })).unwrap();
    assert_eq!((&two["axis"], &two["not_shown"]), (&json!("s"), &json!([])));
    let curves = two["curves"].as_array().unwrap();
    assert_eq!((&curves[0]["net"], &curves[1]["net"], curves.len()), (&json!("N002"), &json!("N001"), 2));
    let points = curves[0]["points"].as_array().unwrap();
    assert!(points.len() <= 20 && points[0][0] == 0.25 && points[points.len() - 1][0] == 0.5);
    // The wave of the second net has its lowest point there.
    let lowest = points.iter().map(|point| point[1].as_f64().unwrap()).fold(f64::INFINITY, f64::min);
    assert_eq!(lowest, -1.0);

    for (more, code, words) in [
        (json!({ "nets": ["SDA"] }), "NOT_FOUND", "no net SDA"),
        (json!({ "currents": ["R1.1"] }), "NOT_FOUND", "`currents`"),
        (json!({ "from": 2 }), "INVALID_ARGS", "go from 0 to 1"),
        (json!({ "points": 201 }), "INVALID_ARGS", "4 to 200"),
        (json!({ "job": JobId::new() }), "NOT_FOUND", "no simulation"),
    ] {
        let error = get(more).unwrap_err();
        assert!(error.code == code && error.message.contains(words), "{error}");
    }
}

#[test]
fn t_tools_22_values_at_rest_and_currents() {
    let bench = Bench::simulated_by(SimulatorProgram::beside_current_exe().unwrap());
    let mut setup = at_rest();
    setup["loads"] = json!([{ "name": "lamp", "plus": { "net": "OUT" }, "draws": { "current": 0.001 } }]);
    setup["currents"] = json!(["R1.1"]);
    let arguments = json!({ "circuit": filter(&bench), "test_setup": setup });
    let job = bench.call("simulate_circuit", arguments).unwrap()["job"].clone();
    let shown = bench.call("get_simulation", json!({ "job": job })).unwrap();
    assert_eq!(shown["axis"], Value::Null);
    let value = |index: usize| &shown["curves"][index];
    assert_eq!(value(0), &json!({ "net": "A", "unit": "V", "held": true, "value": 0.0 }));
    assert_eq!(value(2), &json!({ "net": "OUT", "unit": "V", "value": 4.0 }));
    assert_eq!(value(3), &json!({ "net": "VIN", "unit": "V", "value": 5.0 }));
    assert_eq!(value(4), &json!({ "current": "R1.1", "unit": "A", "value": 0.001 }));
    let refused = bench.call("get_simulation", json!({ "job": job, "from": 1 })).unwrap_err();
    assert!(refused.message.contains("at rest"), "{refused}");
}

#[test]
fn t_tools_25_the_numbers_of_a_simulation_become_a_table_in_the_project() {
    let bench = Bench::simulated_by(FakeSimulator::over_time(2, 5));
    let circuit = bench.change("add_circuit", json!({ "name": "Divider" }))["circuit"].clone();
    let parts = ["R1", "R2"].map(|name| json!({ "symbol": "Device:R", "reference": name, "value": "1k" }));
    let connect = |net: &str, pins: Value| json!({ "type": "connect", "net": net, "pins": pins });
    let edits = json!([
        { "type": "add_components", "components": parts },
        connect("+5V", json!(["R1.1"])),
        connect("=cmd()", json!(["R1.2", "R2.1"])),
        connect("GND", json!(["R2.2"])),
    ]);
    bench.change("edit_circuit", json!({ "circuit": circuit, "edits": edits }));
    let mut setup = over_a_second(&[]);
    setup["sources"][0]["plus"] = json!({ "net": "+5V" });
    let simulate = |setup: &Value| {
        let arguments = json!({ "circuit": circuit, "test_setup": setup });
        bench.call("simulate_circuit", arguments).unwrap()["job"].clone()
    };
    let job = simulate(&setup);
    let export = |path: &str, more: Value| {
        let item = json!({ "type": "simulation", "id": job });
        let mut arguments = json!({ "item": item, "format": "csv", "path": path });
        more.as_object().unwrap().iter().for_each(|(name, value)| arguments[name] = value.clone());
        bench.call("export_file", arguments)
    };
    let written = |path: &str| String::from_utf8(bench.repository.export(path).unwrap()).unwrap();
    let revision = bench.revision();

    assert_eq!(export("out/all.csv", json!({})).unwrap(), json!({ "path": "out/all.csv" }));
    let all = written("out/all.csv");
    let lines: Vec<&str> = all.lines().collect();
    assert_eq!((lines[0], lines[1], lines.len()), (r#""time [s]","V(+5V) [V]","V(=cmd()) [V]""#, "0,0,0", 6));
    export("out/one.csv", json!({ "curves": { "nets": ["=cmd()"], "from": 0.3, "to": 0.6 } })).unwrap();
    assert_eq!(written("out/one.csv"), format!("\"time [s]\",\"V(=cmd()) [V]\"\r\n0.5,{}\r\n", 7f64.sin()));

    for (path, more, code, words) in [
        ("out/all.csv", json!({}), "FILE_EXISTS", "out/all.csv"),
        ("../all.csv", json!({}), "PATH_OUTSIDE_PROJECT", "project folder"),
        ("all.bat", json!({}), "INVALID_ARGS", ".csv"),
        ("all.pdf", json!({ "format": "pdf" }), "INVALID_ARGS", "as csv"),
        ("b.csv", json!({ "curves": { "nets": ["SDA"] } }), "NOT_FOUND", "no net SDA"),
        ("b.csv", json!({ "curves": { "from": 2 } }), "INVALID_ARGS", "go from 0 to 1"),
        ("b.csv", json!({ "item": { "type": "simulation", "id": JobId::new() } }), "NOT_FOUND", "no simulation"),
        ("b.csv", json!({ "item": { "type": "circuit", "id": circuit } }), "INVALID_ARGS", "simulations as csv"),
    ] {
        let error = export(path, more).unwrap_err();
        assert!(error.code == code && error.message.contains(words), "{path}: {error}");
    }
    assert_eq!(bench.repository.export("b.csv"), None);
    assert_eq!(bench.revision(), revision, "exporting changes nothing");
}

#[test]
fn t_tools_26_a_script_is_told_how_to_simulate_without_one() {
    let bench = Bench::new();
    let circuit = filter(&bench);
    for tool in ["simulate_circuit", "get_simulation", "route_board"] {
        let code = format!("design.{tool}({{ circuit: {circuit} }});");
        let error = bench.refused("run_script", json!({ "code": code }));
        assert_eq!((&*error.code, &error.details["cause"]), ("SCRIPT_ERROR", &json!("NOT_IN_SCRIPTS")));
        let way = format!("scripts cannot use {tool}; call it by itself, before or after the script");
        assert!(error.message.contains(&way), "{error}");
    }
}
