//! With a simulator that is played.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

use allsmith_doc_model::Command;
use allsmith_electronics_model::{CircuitEdit, Component, Details};
use allsmith_ids::{CircuitId, JobId};
use allsmith_session::{Actor, ChangeRequest, ErrorCode};
use allsmith_simulation_jobs::{JobState, SimulationJobs, SimulationRequest};
use allsmith_simulation_state::{Measured, Outcome, Unit, WhyLeftOut};
use allsmith_simulator_client::{Run, SimulatorError, testing::FakeSimulator};

use crate::bench::{Bench, SOON, at_rest, waiting};

#[test]
fn t_simjob_01_a_simulation_is_started_and_waited_for() {
    let simulator = Arc::new(FakeSimulator::at_rest(&[4.5, 5.0]));
    let bench = Bench::new(simulator.clone());
    let revision = bench.session.snapshot().revision;
    let end = bench.simulate(at_rest());
    let outcome = Outcome::Value { value: 4.5, unit: Unit::Volts };
    let measured = Measured { name: "output".into(), outcome, passed: None, without: vec!["U1".into()] };
    assert_eq!(end.state, JobState::Done { measurements: vec![measured] });
    assert_eq!((end.circuit, end.actor, end.revision), (bench.circuit, Actor::Agent, revision));
    assert_eq!(end.rests_on.zero.as_str(), "GND");
    let left_out: Vec<_> = end.rests_on.left_out.iter().map(|part| (&*part.reference, part.reason)).collect();
    assert_eq!(left_out, [("U1", WhyLeftOut::NoModel)]);
    assert_eq!(bench.session.snapshot().revision, revision, "it changes nothing");
    assert!(simulator.circuits()[0].contains("\n.op\n"));
}

#[test]
fn t_simjob_03_a_simulation_that_fails_says_why() {
    let cases: [(Result<Run, SimulatorError>, ErrorCode); 5] = [
        (
            Ok(Run { result: None, log: "Warning: singular matrix:  check node v1#branch\n".into() }),
            ErrorCode::NoSolution,
        ),
        (Ok(Run { result: None, log: "something else\n".into() }), ErrorCode::SimulatorFailed),
        (Ok(Run { result: Some(b"nonsense".to_vec()), log: String::new() }), ErrorCode::SimulatorFailed),
        (Err(SimulatorError::Failed { reason: "it crashed".into(), log: String::new() }), ErrorCode::SimulatorFailed),
        (Err(SimulatorError::Unavailable { reason: "it is missing".into() }), ErrorCode::SimulatorUnavailable),
    ];
    for (answer, code) in cases {
        let bench = Bench::new(Arc::new(FakeSimulator::new(move |_, _| answer.clone())));
        let revision = bench.session.snapshot().revision;
        let JobState::Failed { error } = bench.simulate(at_rest()).state else { panic!("{code:?}") };
        assert_eq!(error.code, code, "{error}");
        assert_eq!(bench.session.snapshot().revision, revision);
    }
}

#[test]
fn what_cannot_be_simulated_is_refused_at_once() {
    let bench = Bench::new(Arc::new(FakeSimulator::at_rest(&[])));
    let mut setup = at_rest();
    setup.zero = Some("VSS".into());
    let error = bench.start(setup).unwrap_err();
    assert_eq!((error.code, error.details), (ErrorCode::SetupInvalid, serde_json::json!({ "field": "zero" })));
    let unknown = SimulationRequest { actor: Actor::User, circuit: CircuitId::new(), setup: at_rest() };
    assert_eq!(bench.jobs.start(unknown).unwrap_err().code, ErrorCode::NotFound);
    assert_eq!(bench.jobs.wait(JobId::new(), Duration::ZERO).unwrap_err().code, ErrorCode::NotFound);
}

#[test]
fn t_simjob_03_a_failure_shows_the_last_lines_of_the_log() {
    let log = (1..=20).map(|line| format!("line {line}\r\n\r\n")).collect::<String>();
    let answers =
        [Ok(Run { result: None, log: log.clone() }), Err(SimulatorError::Failed { reason: "it crashed".into(), log })];
    for answer in answers {
        let bench = Bench::new(Arc::new(FakeSimulator::new(move |_, _| answer.clone())));
        let JobState::Failed { error } = bench.simulate(at_rest()).state else { panic!("it has no result") };
        let shown = error.details["log"].as_str().unwrap();
        assert_eq!((shown.lines().count(), shown.lines().last()), (8, Some("line 20")));
    }
}

#[test]
fn closing_a_project_ends_its_simulations() {
    let simulator = waiting();
    let bench = Bench::new(simulator.clone());
    bench.start(at_rest()).unwrap();
    let jobs: SimulationJobs = bench.jobs;
    drop(jobs);
    assert_eq!(Arc::strong_count(&simulator), 1, "no thread uses it any more");
}

/// Both parts in one change, so that no version has one new and one old value.
fn change_values(bench: &Bench, values: [&str; 2]) {
    let state = bench.session.view().circuit(bench.circuit).unwrap();
    let edit = |(component, value): (&Arc<Component>, &str)| {
        let Component { id, reference, footprint, fitted, presence, fields, .. } = Component::clone(component);
        let details = Details { reference, value: value.into(), footprint, fitted, presence, fields };
        CircuitEdit::SetDetails { component: id, details }
    };
    let edits = state.circuit.components.iter().zip(values).map(edit).collect();
    let commands = vec![Command::EditCircuit { circuit: bench.circuit, edits }];
    bench.session.apply(ChangeRequest { actor: Actor::User, base_revision: None, commands, label: None }).unwrap();
}

#[test]
fn t_seam_60_a_circuit_is_simulated_as_it_was_in_one_version() {
    let simulator = Arc::new(FakeSimulator::at_rest(&[4.5, 5.0]));
    let bench = Bench::new(simulator.clone());
    let changed = AtomicBool::new(false);
    thread::scope(|scope| {
        scope.spawn(|| {
            for round in 0..40 {
                change_values(&bench, if round % 2 == 0 { ["2k", "2u"] } else { ["1k", "1u"] });
            }
            changed.store(true, Ordering::Relaxed);
        });
        while !changed.load(Ordering::Relaxed) {
            let end = bench.simulate(at_rest());
            assert!(matches!(end.state, JobState::Done { .. }), "{end:?}");
        }
    });
    let circuits = simulator.circuits();
    assert!(!circuits.is_empty());
    for circuit in circuits {
        let values: Vec<&str> = circuit.lines().skip(1).take(2).filter_map(|line| line.split(' ').nth(3)).collect();
        assert!(values == ["1e3", "1e-6"] || values == ["2e3", "2e-6"], "{circuit}");
    }
}

#[test]
fn t_simjob_02_a_result_belongs_to_the_version_it_was_started_with() {
    let bench = Bench::new(waiting());
    let started = bench.start(at_rest()).unwrap();
    change_values(&bench, ["2k", "2u"]);
    bench.jobs.stop(started.job).unwrap();
    let end = bench.jobs.wait(started.job, SOON).unwrap();
    assert_eq!(end.revision, started.revision);
    assert_eq!(bench.session.snapshot().revision, started.revision + 1, "only the change of the user");
}
