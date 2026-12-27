//! The real simulator, used by an agent.

use std::{
    fs,
    path::{Path, PathBuf},
    process,
    sync::Arc,
    time::{Duration, Instant, SystemTime},
};

use allsmith_doc_model::{Command, PartId};
use allsmith_project_store::{FolderRepository, ProjectRepository};
use allsmith_session::{Actor, HostMode, Recovery, RecoveryAnswer};
use allsmith_simulation_jobs::{Setup, SimulationJobs, SimulationRequest};
use allsmith_simulator_client::SimulatorProgram;
use serde_json::{Value, json};

use crate::support::{
    agent::Agent,
    built,
    filter::{assert_is_charged, in_steps, ladder, rc_filter, simulate},
    open,
    programs::{app_folder, assert_simulators_go, simulators_of, start_app, work_until_killed},
    user,
};

/// A simulator has to be gone this soon after the program that started it (Q21).
const GONE_AFTER: Duration = Duration::from_secs(1);
/// The most that are allowed. With the ladder of `LONG_LADDER` they take several seconds.
const MOST_STEPS: u32 = 2_000_000;
const LONG_LADDER: usize = 30;

/// Every file in the folder, and when it was written.
fn files(folder: &Path) -> Vec<(PathBuf, SystemTime)> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).unwrap().map(Result::unwrap) {
        if entry.file_type().unwrap().is_dir() {
            found.extend(files(&entry.path()));
        } else {
            found.push((entry.path(), entry.metadata().unwrap().modified().unwrap()));
        }
    }
    found
}

#[test]
fn t_e2e_20_an_agent_without_the_app_draws_a_circuit_and_simulates_it() {
    let folder = tempfile::tempdir().unwrap();
    let mut agent = Agent::start(folder.path());
    let circuit = rc_filter(&mut agent);
    let (before, saved) = (agent.read("get_model", json!({})), files(folder.path()));
    let simulated = simulate(&mut agent, &circuit);
    assert_is_charged(&simulated);
    assert_eq!(simulated["rests_on"]["left_out"], json!([]));
    assert_eq!(simulated["rests_on"]["held"], json!([]));
    assert_eq!(agent.read("get_model", json!({})), before);
    assert_eq!(files(folder.path()), saved, "a simulation writes nothing into the project");
    agent.client.finish();

    let session = open(folder.path(), HostMode::App);
    let project = &session.snapshot().project;
    assert_eq!((project.circuits.len(), project.circuits[0].name.as_str()), (1, "Filter"));
    assert_eq!((project.parts.len(), project.boards.len()), (0, 0));
}

#[test]
fn t_mcp_10_when_its_client_leaves_no_simulator_is_left_and_the_project_stays() {
    for leave in [|agent: Agent| agent.client.kill(), |agent: Agent| drop(agent.client.finish())] {
        let folder = tempfile::tempdir().unwrap();
        let mut agent = Agent::start(folder.path());
        let circuit = ladder(&mut agent, LONG_LADDER);
        let started = json!({ "circuit": circuit, "test_setup": in_steps(MOST_STEPS), "wait_seconds": 0 });
        assert_eq!(agent.read("simulate_circuit", started)["state"], "running");
        let server = agent.client.id();
        while simulators_of(server) == 0 {}
        let saved = files(folder.path());
        leave(agent);
        assert_simulators_go(server, Instant::now(), GONE_AFTER);
        let after = files(folder.path());
        let changed: Vec<_> = saved.iter().filter(|file| !after.contains(file)).collect();
        assert!(changed.is_empty(), "{changed:?}");
        assert!(FolderRepository::open(folder.path()).unwrap().load().unwrap().is_some());
    }
}

#[test]
#[ignore = "not a test: the app that t_e2e_25 starts and kills"]
fn app_with_a_running_simulation() {
    let Some(folder) = app_folder() else { return };
    let session = Arc::new(open(&folder, HostMode::App));
    let circuit = session.snapshot().project.circuits[0].id;
    user(&session, vec![Command::AddPart { id: PartId::new(), name: "Unsaved".into() }]).unwrap();
    let jobs = SimulationJobs::new(session, Arc::new(SimulatorProgram::beside(&built("cad-mcp"))), |_| {});
    let setup = serde_json::from_value(in_steps(MOST_STEPS)).unwrap();
    jobs.start(SimulationRequest { actor: Actor::User, circuit, setup: Setup::Sent(Box::new(setup)) }).unwrap();
    while simulators_of(process::id()) == 0 {}
    work_until_killed();
}

#[test]
fn t_e2e_25_a_crash_while_simulating_costs_nothing_that_was_there_before() {
    let folder = tempfile::tempdir().unwrap();
    let mut agent = Agent::start(folder.path());
    ladder(&mut agent, LONG_LADDER);
    agent.client.finish();
    let mut app = start_app("simulation::app_with_a_running_simulation", folder.path());
    app.kill().unwrap();
    app.wait().unwrap();
    assert_simulators_go(app.id(), Instant::now(), GONE_AFTER);

    let session = open(folder.path(), HostMode::App);
    assert_eq!(session.recovery(), Recovery::Available);
    session.recover(RecoveryAnswer::Restore).unwrap();
    let project = session.snapshot().project.clone();
    assert_eq!((project.parts[0].name.as_str(), project.circuits.len()), ("Unsaved", 1));
}

#[test]
fn t_e2e_26_a_circuit_of_300_parts_is_simulated_over_20_000_steps_within_five_seconds() {
    let folder = tempfile::tempdir().unwrap();
    let mut agent = Agent::start(folder.path());
    let circuit = ladder(&mut agent, 150);
    let mut setup = in_steps(20_000);
    let last = json!({ "voltage": { "plus": { "net": "N150" } } });
    setup["measurements"] = json!([{ "name": "end", "of": last, "value": { "type": "at_time", "time": 1 } }]);
    let begun = Instant::now();
    let simulated = agent.read("simulate_circuit", json!({ "circuit": circuit, "test_setup": setup }));
    let took = begun.elapsed();
    assert!(took < Duration::from_secs(5), "{took:?}");
    let volts = simulated["measurements"][0]["value"].as_f64().unwrap_or_else(|| panic!("{simulated}"));
    assert!((volts - 5.0).abs() < 1e-3, "{volts}");
    let shown = agent.read("get_simulation", json!({ "job": simulated["job"], "nets": ["N1", "N150"] }));
    let points = |index: usize| shown["curves"][index]["points"].as_array().map(Vec::len);
    assert!((0..2).all(|index| points(index).is_some_and(|count| (2..=200).contains(&count))), "{shown}");
    assert_eq!(shown["not_shown"], Value::Array(Vec::new()));
    println!("300 parts over 20,000 steps took {took:?}");
    agent.client.finish();
}
