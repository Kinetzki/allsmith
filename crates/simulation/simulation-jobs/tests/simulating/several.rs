//! T-SIMJOB-13 and T-SIMJOB-14: simulations that take several runs.

use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
    time::Duration,
};

use allsmith_electronics_model::{CircuitEdit, Component, Details, SavedSetup, TestSetup, testing::Sample};
use allsmith_ids::TestSetupId;
use allsmith_session::{Actor, ErrorCode};
use allsmith_simulation_jobs::{CurvesRequest, JobState, Runs, Setup, Shown, SimulationReport, WhyStopped};
use allsmith_simulation_state::{AtValue, ChangedValue, FoundIn, Measured, Outcome, Spread, Unit};
use allsmith_simulator_client::{
    Run, SimulatorError, SimulatorProgram, Stop,
    testing::{FakeSimulator, at_rest as found},
};
use serde_json::{Value, json};

use crate::bench::{Bench, at_rest, quantity};

const GAVE_UP: &str = "Warning: singular matrix:  check node n1\n";

/// What the text gives the first resistor.
fn ohms(circuit: &str) -> f64 {
    let line = circuit.lines().find(|line| line.starts_with("r1 ")).unwrap();
    line.rsplit(' ').next().unwrap().parse().unwrap()
}

/// The volts at `OUT` are the kiloohms of `R1`, and it finds nothing for those in `without`.
fn kiloohms(without: &'static [f64]) -> impl Fn(&str, &Stop) -> Result<Run, SimulatorError> {
    move |circuit, _| {
        let volts = ohms(circuit) / 1e3;
        let result = (!without.contains(&volts)).then(|| found(&[volts, 5.0]));
        Ok(Run { log: if result.is_none() { GAVE_UP.into() } else { String::new() }, result })
    }
}

fn varied(variation: Value) -> TestSetup {
    let mut setup = at_rest();
    setup.measurements[0].at_least = Some(quantity(0.0));
    setup.variation = Some(serde_json::from_value(variation).unwrap());
    setup
}

fn sweep(ohms: &[u32]) -> TestSetup {
    varied(json!({ "type": "sweep", "of": { "component": "R1" }, "values": { "list": ohms } }))
}

fn tolerances(way: Value) -> TestSetup {
    varied(json!({ "type": "tolerances", "way": way, "of": { "resistors": 1 } }))
}

fn spread(measurements: &[Measured]) -> (Spread, Option<bool>) {
    let [Measured { outcome: Outcome::Spread(spread), passed, .. }] = measurements else { panic!("{measurements:?}") };
    (*spread, *passed)
}

fn runs(report: &SimulationReport) -> &Runs {
    report.runs.as_ref().expect("it has a variation")
}

#[test]
fn t_simjob_13_a_run_that_fails_is_listed_and_the_others_count() {
    let bench = Bench::new(Arc::new(FakeSimulator::new(kiloohms(&[2.0]))));
    let started = bench.start(sweep(&[1000, 2000, 3000])).unwrap();
    assert_eq!((runs(&started).of, runs(&started).failed), (3, 0));
    let end = bench.wait(started.job);
    let JobState::Done { measurements, .. } = &end.state else { panic!("{end:?}") };
    let [lowest, highest] = [(1.0, 1), (3.0, 3)].map(|(value, run)| FoundIn { value, run });
    let expected = Spread { lowest, highest, as_drawn: None, passed: Some(2), without_value: 1 };
    assert_eq!(spread(measurements), (expected, Some(false)));

    let Runs { done, of, failed, failures, varied } = runs(&end);
    assert_eq!((*done, *of, *failed), (3, 3, 1));
    let [failure] = &failures[..] else { panic!("{failures:?}") };
    let changed = ChangedValue { name: "R1".into(), value: 2000.0, unit: Unit::Ohms };
    assert_eq!((failure.run, &failure.changed[..], failure.error.code), (2, &[changed][..], ErrorCode::NoSolution));
    let at = |run, value, measured| AtValue { run, value, measured: vec![measured] };
    assert_eq!(varied.values, [at(1, 1000.0, Some(1.0)), at(2, 2000.0, None), at(3, 3000.0, Some(3.0))]);
}

#[test]
fn t_simjob_13_when_all_runs_fail_the_simulation_has_failed() {
    let bench = Bench::new(Arc::new(FakeSimulator::new(kiloohms(&[1.0, 2.0]))));
    let end = bench.simulate(sweep(&[1000, 2000]));
    let JobState::Failed { error } = &end.state else { panic!("{end:?}") };
    assert_eq!((error.code, runs(&end).failed), (ErrorCode::NoSolution, 2));

    let simulator =
        Arc::new(FakeSimulator::new(|_, _| Err(SimulatorError::Unavailable { reason: "it is missing".into() })));
    let end = Bench::new(simulator.clone()).simulate(sweep(&[1000, 2000]));
    assert!(matches!(&end.state, JobState::Failed { error } if error.code == ErrorCode::SimulatorUnavailable));
    assert_eq!(simulator.circuits().len(), 1, "it will not be there for the second run either");
}

/// Answers three times, and then comes to no end until it is stopped.
fn stopped_after_three(setup: TestSetup) -> (Bench, TestSetupId, SimulationReport) {
    let (answered, simulate) = (AtomicUsize::new(0), kiloohms(&[]));
    let simulator = Arc::new(FakeSimulator::new(move |circuit, stop| {
        if answered.fetch_add(1, Ordering::Relaxed) < 3 {
            return simulate(circuit, stop);
        }
        while !stop.is_set() {
            thread::sleep(Duration::from_millis(5));
        }
        Err(SimulatorError::Stopped)
    }));
    let bench = Bench::new(simulator.clone());
    let id = TestSetupId::new();
    let test_setup = SavedSetup { id, name: "Supply".into(), setup, shown: Vec::new() };
    bench.change(vec![CircuitEdit::SetTestSetup { test_setup }]);
    let job = bench.start_with(Actor::User, Setup::Saved(id)).unwrap().job;
    while simulator.circuits().len() < 4 {
        thread::sleep(Duration::from_millis(5));
    }
    bench.jobs.stop(job).unwrap();
    let end = bench.wait(job);
    (bench, id, end)
}

#[test]
fn t_simjob_14_the_runs_that_were_done_are_kept_but_nothing_counts_as_passed() {
    for (setup, of) in [
        (sweep(&[1000, 2000, 3000, 4000, 5000]), 5),
        (tolerances(json!({ "type": "random", "runs": 20 })), 21),
        // As drawn, and with R1 at its upper end. There is no third run without a second resistor.
        (tolerances(json!({ "type": "extremes" })), 4),
    ] {
        let (bench, id, end) = stopped_after_three(setup);
        let JobState::Stopped { why: WhyStopped::Asked, measurements, .. } = &end.state else { panic!("{end:?}") };
        let (spread, passed) = spread(measurements);
        assert_eq!((spread.passed, passed), (Some(3), None), "the others could still be out of the limits");
        assert_eq!((runs(&end).done, runs(&end).of), (3, of));
        assert_eq!(bench.jobs.results(bench.circuit, id).unwrap().latest, Some(end.clone()));
        let curves = bench.jobs.curves(end.job, &CurvesRequest::default()).unwrap().curves;
        assert!(curves.iter().any(|curve| curve.run == Some(spread.highest.run)), "{curves:?}");
    }
}

#[test]
fn each_curve_says_which_run_it_is_from() {
    let bench = Bench::new(Arc::new(FakeSimulator::new(kiloohms(&[2.0]))));
    let job = bench.simulate(sweep(&[1000, 2000, 3000])).job;
    let of = vec![allsmith_simulation_jobs::Recorded::Net("OUT".into())];
    let shown = |runs: &[usize]| {
        let request = CurvesRequest { of: of.clone(), runs: runs.to_vec(), ..CurvesRequest::default() };
        let shown = bench.jobs.curves(job, &request).unwrap();
        let curves: Vec<_> = shown.curves.iter().map(|curve| (curve.run, curve.shown.clone())).collect();
        (curves, shown.missing_runs)
    };
    let [first, third] = [(1, 1.0), (3, 3.0)].map(|(run, volts)| (Some(run), Shown::Value(volts)));
    assert_eq!(shown(&[]), (vec![first.clone(), third.clone()], vec![]));
    assert_eq!(shown(&[3, 2, 3]), (vec![third], vec![2]), "the second has failed");
    assert_eq!(shown(&[7]), (vec![], vec![7]));
}

#[test]
fn of_random_runs_only_the_farthest_keep_their_curves() {
    let bench = Bench::new(Arc::new(FakeSimulator::new(kiloohms(&[]))));
    let end = bench.simulate(tolerances(json!({ "type": "random", "runs": 50 })));
    let JobState::Done { measurements, .. } = &end.state else { panic!("{end:?}") };
    let (Spread { lowest, highest, as_drawn, passed, .. }, all_passed) = spread(measurements);
    assert!(0.99 <= lowest.value && lowest.value < 1.0 && 1.0 < highest.value && highest.value <= 1.01);
    assert_eq!((as_drawn, passed, all_passed), (Some(1.0), Some(51), Some(true)));
    let curves = bench.jobs.curves(end.job, &CurvesRequest::default()).unwrap().curves;
    let mut kept: Vec<usize> = curves.iter().filter_map(|curve| curve.run).collect();
    kept.dedup();
    let mut expected = vec![1, lowest.run, highest.run];
    expected.sort_unstable();
    kept.sort_unstable();
    kept.dedup();
    assert_eq!(kept, expected);
}

#[test]
fn news_of_the_runs_arrives_now_and_then() {
    let slow = |circuit: &str, stop: &Stop| {
        thread::sleep(Duration::from_millis(60));
        kiloohms(&[])(circuit, stop)
    };
    let bench = Bench::new(Arc::new(FakeSimulator::new(slow)));
    let end = bench.simulate(sweep(&[1000, 2000, 3000, 4000, 5000, 6000, 7000, 8000]));
    let heard = bench.heard.lock().unwrap();
    let running: Vec<_> =
        heard.iter().filter(|report| report.state == JobState::Running).map(|report| runs(report).done).collect();
    assert!((2..=4).contains(&running.len()) && running.is_sorted() && running[0] == 0, "{running:?}");
    assert_eq!(heard.last(), Some(&end));
}

#[test]
fn a_result_with_tolerances_is_outdated_when_a_tolerance_has_changed() {
    let bench = Bench::new(Arc::new(FakeSimulator::new(kiloohms(&[]))));
    let mut saved = Vec::new();
    for setup in [tolerances(json!({ "type": "extremes" })), at_rest()] {
        let test_setup = SavedSetup { id: TestSetupId::new(), name: format!("{}", saved.len()), setup, shown: vec![] };
        saved.push(test_setup.id);
        bench.change(vec![CircuitEdit::SetTestSetup { test_setup }]);
    }
    for id in &saved {
        bench.wait(bench.start_with(Actor::User, Setup::Saved(*id)).unwrap().job);
    }
    let are_outdated =
        || saved.iter().map(|id| bench.jobs.results(bench.circuit, *id).unwrap().is_outdated).collect::<Vec<_>>();
    assert_eq!(are_outdated(), [false, false]);
    let circuit = Arc::clone(&bench.session.view().circuit(bench.circuit).unwrap().circuit);
    let Component { id, reference, value, footprint, fitted, presence, mut fields, .. } =
        Component::clone(&circuit.components[0]);
    fields.insert("Tolerance".into(), "5%".into());
    let details = Details { reference, value, footprint, fitted, presence, fields };
    bench.change(vec![CircuitEdit::SetDetails { component: id, details }]);
    assert_eq!(are_outdated(), [true, false]);
}

/// 5 V over two resistors of 10 kΩ.
fn divider() -> Sample {
    let sample = Sample::new().with("R", &["R1", "R2"]);
    let sample = sample.connect("VIN", &[("R1", "1")]).connect("OUT", &[("R1", "2"), ("R2", "1")]);
    let mut sample = sample.connect("GND", &[("R2", "2")]);
    for component in &mut sample.circuit.components {
        Arc::make_mut(component).value = "10k".into();
    }
    sample
}

#[test]
fn the_real_simulator_finds_both_ends_of_a_divider() {
    let bench = Bench::with(divider(), Arc::new(SimulatorProgram::beside_current_exe().unwrap()));
    let end = bench.simulate(tolerances(json!({ "type": "extremes" })));
    let JobState::Done { measurements, .. } = &end.state else { panic!("{end:?}") };
    let (Spread { lowest, highest, as_drawn, .. }, _) = spread(measurements);
    assert_eq!((lowest.value, as_drawn, highest.value), (2.475, Some(2.5), 2.525));
    let influences = &runs(&end).varied.tolerances.as_ref().unwrap().influences[0];
    let parts: Vec<_> = influences.iter().map(|influence| (&*influence.part, influence.change > 0.0)).collect();
    assert_eq!((runs(&end).of, parts), (5, vec![("R1", false), ("R2", true)]));

    let warm = json!({ "type": "temperatures", "values": { "list": [-55, 175] } });
    let end = bench.simulate(varied(warm));
    let JobState::Done { measurements, .. } = &end.state else { panic!("{end:?}") };
    assert_eq!(spread(measurements).0.lowest.value, 2.5, "resistors do not care");
}
