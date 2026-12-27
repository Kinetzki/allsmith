//! The simulator in the window.

use std::{
    path::Path,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use allsmith_desktop_lib::{
    project::OpenProject,
    simulation::{export_picked, models_in_picked},
};
use allsmith_doc_model::{CircuitId, Command, JobId, TestSetupId};
use allsmith_electronics_model::{CircuitEdit, SavedSetup, testing::Sample};
use allsmith_session::{Actor, ChangeRequest, ErrorCode, Session, testing::samples::electronics};
use allsmith_simulation_jobs::{Recorded, Setup, SimulationRequest, TableRequest};
use allsmith_simulator_client::{SimulatorError, testing::FakeSimulator};
use serde_json::{Value, json};

use crate::support::{Window, no_router, on_disk};

pub const SOON: Duration = Duration::from_secs(20);

/// Two resistors of 1 kΩ from `VIN` over `OUT` to `GND`, and a test setup with 5 V at `VIN`.
pub fn divider(session: &Session) -> (CircuitId, TestSetupId) {
    let sample = Sample::new().with("R", &["R1", "R2"]);
    let mut sample = sample
        .connect("VIN", &[("R1", "1")])
        .connect("OUT", &[("R1", "2"), ("R2", "1")])
        .connect("GND", &[("R2", "2")]);
    for component in &mut sample.circuit.components {
        Arc::make_mut(component).value = "1k".into();
    }
    let (circuit, test_setup) = (sample.circuit.id, supplied());
    let id = test_setup.id;
    let mut commands = electronics(&sample, sample.board());
    commands.push(Command::EditCircuit { circuit, edits: vec![CircuitEdit::SetTestSetup { test_setup }] });
    session.apply(ChangeRequest { actor: Actor::User, base_revision: None, commands, label: None }).unwrap();
    (circuit, id)
}

fn supplied() -> SavedSetup {
    let setup = json!({
        "id": TestSetupId::new(),
        "name": "Supply",
        "setup": {
            "sources": [
                { "name": "supply", "plus": { "net": "VIN" }, "gives": { "voltage": { "type": "constant", "value": 5 } } },
            ],
            "calculation": { "type": "at_rest" },
            "measurements": [
                { "name": "half", "of": { "voltage": { "plus": { "net": "OUT" } } }, "value": { "type": "at_rest" } },
            ],
        },
    });
    serde_json::from_value(setup).unwrap()
}

pub fn started_by(actor: Actor, project: &OpenProject, (circuit, setup): (CircuitId, TestSetupId)) -> JobId {
    let setup = Setup::Saved(setup);
    project.simulations.start(SimulationRequest { actor, circuit, setup }).unwrap().job
}

/// A saved project with the divider.
struct Desk {
    window: Window,
    test: (CircuitId, TestSetupId),
}

impl Desk {
    fn simulated_by(simulator: FakeSimulator) -> Self {
        let mut folders = Vec::new();
        let connect = |disk: &Path| {
            folders = ["Divider", "Other"].map(|name| disk.join(name)).to_vec();
            folders.iter().for_each(|folder| std::fs::create_dir(folder).unwrap());
            (on_disk(), folders.clone())
        };
        let window = Window::with_programs(no_router(), simulator, connect, true);
        window.open(&folders[0]);
        let test = divider(&window.session());
        window.call("project_save", json!({}));
        Self { window, test }
    }

    fn test_setup(&self) -> Value {
        json!({ "circuit": self.test.0, "testSetup": self.test.1 })
    }

    fn start(&self) -> Value {
        self.window.call("simulation_start", self.test_setup())
    }

    fn results(&self) -> Value {
        self.window.call("simulation_results", self.test_setup())
    }

    fn project(&self) -> Arc<OpenProject> {
        self.window.desktop().projects.opened().unwrap()
    }
}

/// Until the window has heard so many steps.
fn steps(heard: &Mutex<Vec<Value>>, count: usize) -> Vec<Value> {
    let begun = Instant::now();
    loop {
        let steps = heard.lock().unwrap().clone();
        if steps.len() >= count {
            assert_eq!(steps.len(), count, "{steps:?}");
            return steps;
        }
        assert!(begun.elapsed() < SOON, "the window heard only {steps:?}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn t_shell_20_a_simulation_is_started_and_read_in_the_window() {
    let desk = Desk::simulated_by(FakeSimulator::at_rest(&[2.5, 5.0]));
    let window = &desk.window;
    assert_eq!(desk.results(), json!({ "latest": null, "before": null, "outdated": false }));
    let heard = window.heard("simulation");
    let started = desk.start();
    assert_eq!((&started["actor"], &started["test_setup"]), (&json!("user"), &json!(desk.test.1)));
    let done = steps(&heard, 2).pop().unwrap();
    assert_eq!((&done["job"], &done["state"]), (&started["job"], &json!("done")));
    assert_eq!(done["measurements"], json!([{ "name": "half", "value": 2.5, "unit": "V" }]));
    assert_eq!(desk.results(), json!({ "latest": done, "before": null, "outdated": false }));

    let curves =
        |job: &Value, of: Value, points: usize| json!({ "job": job, "of": of, "part": null, "points": points });
    let job = &done["job"];
    let shown = window.call("simulation_curves", curves(job, json!([{ "net": "OUT" }, { "current": "R1.1" }]), 400));
    assert_eq!(
        (&shown["axis"], &shown["curves"]),
        (&Value::Null, &json!([{ "net": "OUT", "unit": "V", "value": 2.5 }]))
    );
    assert_eq!(shown["missing"][0]["current"], "R1.1");

    let unknown = json!({ "circuit": desk.test.0, "testSetup": TestSetupId::new() });
    for (command, arguments, code) in [
        ("simulation_start", unknown.clone(), "NOT_FOUND"),
        ("simulation_results", unknown, "NOT_FOUND"),
        ("simulation_stop", json!({ "job": JobId::new() }), "NOT_FOUND"),
        ("simulation_curves", curves(&json!(JobId::new()), json!([]), 400), "NOT_FOUND"),
        ("simulation_curves", curves(job, json!([]), 3), "INVALID_ARGS"),
        ("simulation_curves", curves(job, json!([]), 5_001), "INVALID_ARGS"),
    ] {
        assert_eq!(window.refusal(command, arguments)["code"], code, "{command}");
    }
}

#[test]
fn the_window_picks_the_runs_whose_curves_it_shows() {
    let desk = Desk::simulated_by(FakeSimulator::at_rest(&[2.5, 5.0]));
    let mut swept = supplied();
    swept.id = desk.test.1;
    let values = json!({ "list": [1000, 2000, 3000] });
    let variation = json!({ "type": "sweep", "of": { "component": "R1" }, "values": values });
    swept.setup.variation = Some(serde_json::from_value(variation).unwrap());
    let edits = vec![CircuitEdit::SetTestSetup { test_setup: swept }];
    let commands = vec![Command::EditCircuit { circuit: desk.test.0, edits }];
    let request = ChangeRequest { actor: Actor::User, base_revision: None, commands, label: None };
    desk.window.session().apply(request).unwrap();
    let heard = desk.window.heard("simulation");
    let started = desk.start();
    assert_eq!((&started["runs"]["done"], &started["runs"]["of"]), (&json!(0), &json!(3)));
    let done = steps(&heard, 2).pop().unwrap();
    assert_eq!((&done["state"], &done["runs"]["done"]), (&json!("done"), &json!(3)));
    assert_eq!(done["runs"]["values"][1], json!({ "run": 2, "value": 2000.0, "measured": [2.5] }));

    let shown = |runs: Value| {
        let of = json!([{ "net": "OUT" }]);
        let mut arguments = json!({ "job": done["job"], "of": of, "part": null, "points": 400 });
        if !runs.is_null() {
            arguments["runs"] = runs;
        }
        let shown = desk.window.call("simulation_curves", arguments);
        let runs = shown["curves"].as_array().unwrap().iter().map(|curve| curve["run"].clone());
        (runs.collect::<Vec<_>>(), shown["missing_runs"].clone())
    };
    assert_eq!(shown(Value::Null), (vec![json!(1), json!(2), json!(3)], Value::Null));
    assert_eq!(shown(json!([])), shown(Value::Null));
    assert_eq!(shown(json!([3, 9])), (vec![json!(3)], json!([9])));
}

#[test]
fn t_shell_22_the_user_exports_the_numbers_to_where_they_want() {
    let desk = Desk::simulated_by(FakeSimulator::at_rest(&[2.5, 5.0]));
    let heard = desk.window.heard("simulation");
    let job = started_by(Actor::User, &desk.project(), desk.test);
    steps(&heard, 2);
    let request = TableRequest { of: vec![Recorded::Net("OUT".into())], part: None };
    let file = desk.project().folder.with_file_name("numbers.csv");
    let mut proposed = String::new();
    let mut export = |picked: Option<&Path>, request: &TableRequest| {
        let pick = |name: &str| {
            proposed = name.to_owned();
            Ok(picked.map(Path::to_owned))
        };
        export_picked(&desk.project(), job, request, pick)
    };
    for _ in 0..2 {
        assert_eq!(export(Some(&file), &request).unwrap().as_ref(), Some(&file), "the dialog has asked before");
    }
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "\"V(OUT) [V]\"\r\n2.5\r\n");
    assert_eq!(export(None, &request).unwrap(), None);

    let nowhere = file.with_file_name("missing").join("numbers.csv");
    assert_eq!(export(Some(&nowhere), &request).unwrap_err().code, ErrorCode::SaveFailed);
    let folder = desk.project().folder.clone();
    assert_eq!(export(Some(&folder), &request).unwrap_err().code, ErrorCode::SaveFailed);
    let unknown = TableRequest { of: vec![Recorded::Net("SDA".into())], part: None };
    assert_eq!(export(Some(&file), &unknown).unwrap_err().code, ErrorCode::NotFound);
    let circuit = &desk.window.session().snapshot().project.circuits[0].name;
    assert_eq!(proposed, format!("{circuit}, Supply"));
}

#[test]
fn t_seam_65_the_window_hears_of_every_step_in_its_order() {
    let desk = Desk::simulated_by(FakeSimulator::endless());
    let heard = desk.window.heard("simulation");
    let [first, second] = [desk.start(), desk.start()];
    assert_eq!((&first["state"], &second["state"]), (&json!("running"), &json!("waiting")));
    for (report, so_far) in [(&first, 4), (&second, 5)] {
        assert_eq!(desk.window.call("simulation_stop", json!({ "job": report["job"] })), Value::Null);
        steps(&heard, so_far);
    }
    let told: Vec<_> = steps(&heard, 5).iter().map(|step| (step["job"].clone(), step["state"].clone())).collect();
    let step = |report: &Value, state: &str| (report["job"].clone(), json!(state));
    let expected = [
        step(&first, "running"),
        step(&second, "waiting"),
        step(&first, "stopped"),
        step(&second, "running"),
        step(&second, "stopped"),
    ];
    assert_eq!(told, expected);
    assert_eq!(desk.results()["latest"], Value::Null, "what was stopped is no result");
}

#[test]
fn t_seam_65_a_simulator_that_is_missing_reaches_the_window() {
    let missing = |_: &str, _: &_| Err(SimulatorError::Unavailable { reason: "ngspice.exe is missing".into() });
    let desk = Desk::simulated_by(FakeSimulator::new(missing));
    let heard = desk.window.heard("simulation");
    desk.start();
    let failed = steps(&heard, 2).pop().unwrap();
    assert_eq!((&failed["state"], &failed["error"]["code"]), (&json!("failed"), &json!("SIMULATOR_UNAVAILABLE")));
}

#[test]
fn t_shell_21_locking_agents_out_ends_their_simulations_only() {
    let desk = Desk::simulated_by(FakeSimulator::endless());
    let heard = desk.window.heard("simulation");
    let agents = started_by(Actor::Agent, &desk.project(), desk.test);
    let own = desk.start();
    desk.window.call("agent_set_enabled", json!({ "enabled": false }));
    let last = steps(&heard, 4).split_off(2);
    assert_eq!((&last[0]["job"], &last[0]["state"]), (&json!(agents), &json!("stopped")));
    assert_eq!((&last[1]["job"], &last[1]["state"]), (&own["job"], &json!("running")));
}

#[test]
fn t_simjob_09_another_project_knows_nothing_of_the_simulations_before() {
    let desk = Desk::simulated_by(FakeSimulator::endless());
    let heard = desk.window.heard("simulation");
    let job = desk.start()["job"].clone();
    let other = Path::new(&desk.project().folder).with_file_name("Other");
    desk.window.open(&other);
    assert_eq!(steps(&heard, 2)[1]["state"], "stopped");
    assert_eq!(desk.window.refusal("simulation_stop", json!({ "job": job }))["code"], "NOT_FOUND");
}

const REGULATOR: &str = ".tran 1u 1m\n.subckt REG 1 2\nr1 1 2 1k\n.ends REG\n";

/// Gives `R1` a model out of a file, as the window does.
fn from_file(desk: &Desk, path: &Path, pins: Value) -> Value {
    let circuit = desk.window.session().snapshot().project.circuits[0].clone();
    let r1 = circuit.by_reference("R1").unwrap().id;
    let source = json!({ "type": "file", "path": path, "entry": "REG" });
    json!({ "circuit": circuit.id, "components": [r1], "andAlike": false, "source": source, "pins": pins })
}

#[test]
fn the_window_gives_a_component_only_a_model_from_a_file_that_the_user_picked() {
    let desk = Desk::simulated_by(FakeSimulator::at_rest(&[2.5, 5.0]));
    let file = desk.project().folder.with_file_name("regulator.lib");
    std::fs::write(&file, REGULATOR).unwrap();
    let unseen = desk.window.refusal("simulation_give_model", from_file(&desk, &file, Value::Null));
    assert_eq!(
        (&unseen["code"], &unseen["message"]),
        (&json!("INVALID_ARGS"), &json!("that file was not picked in this project"))
    );

    let picked = models_in_picked(&desk.project(), file.clone()).unwrap();
    assert_eq!((&picked.path, &*picked.models.models[0].name), (&file, "REG"));
    assert_eq!(picked.models.left_out[0].statement, ".tran 1u 1m");
    let unclear = desk.window.refusal("simulation_give_model", from_file(&desk, &file, Value::Null));
    assert_eq!((&unclear["code"], &unclear["details"]["model_pins"]), (&json!("PINS_UNMATCHED"), &json!(["1", "2"])));
    let pins = json!([{ "1": "2", "2": "1" }]);
    let given = desk.window.call("simulation_give_model", from_file(&desk, &file, pins));
    let project = desk.window.session().snapshot().project.clone();
    assert_eq!(given["model"], json!(project.simulation_models[0].id));

    let missing = file.with_file_name("missing.lib");
    assert_eq!(models_in_picked(&desk.project(), missing.clone()).unwrap_err().code, ErrorCode::NotFound);
    assert_eq!(
        desk.window.refusal("simulation_give_model", from_file(&desk, &missing, Value::Null))["code"],
        "INVALID_ARGS"
    );
}

#[test]
fn the_window_shows_how_each_component_is_simulated() {
    let desk = Desk::simulated_by(FakeSimulator::at_rest(&[2.5, 5.0]));
    let circuit = &desk.window.session().snapshot().project.circuits[0].clone();
    let (r1, r2) = (&circuit.components[0], &circuit.components[1]);
    let values = json!({ "kind": "switch", "is_closed": true, "resistance": 0.05 });
    let source = json!({ "type": "data_sheet", "values": values });
    let pins = json!([{ "1": "1", "2": "2" }]);
    let arguments =
        json!({ "circuit": circuit.id, "components": [r2.id], "andAlike": false, "source": source, "pins": pins });
    desk.window.call("simulation_give_model", arguments);
    let parts = desk.window.call("simulation_parts", json!({ "circuit": circuit.id }));
    let expected = json!([
        { "component": r1.id, "reference": "R1", "role": "value", "value": 1000.0, "unit": "Ω" },
        { "component": r2.id, "reference": "R2", "role": "model" },
    ]);
    assert_eq!(parts, expected);
    let unknown = desk.window.refusal("simulation_parts", json!({ "circuit": CircuitId::new() }));
    assert_eq!(unknown["code"], "NOT_FOUND");
}
