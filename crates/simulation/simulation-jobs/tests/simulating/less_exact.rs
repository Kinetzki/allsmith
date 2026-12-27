//! T-SIMJOB-18: over time, the simulator can give up because no step is short enough for its accuracy.

use std::{num::NonZeroUsize, sync::Arc, thread, time::Duration};

use allsmith_electronics_model::{Calculation, Signal, Source, Start, Supplied, TestSetup};
use allsmith_session::ErrorCode;
use allsmith_simulation_jobs::{CurvesRequest, JobState, Recorded, Shown, WhyStopped};
use allsmith_simulation_state::Outcome;
use allsmith_simulator_client::{
    Run, Simulator, SimulatorError, SimulatorProgram, Stop,
    testing::{FakeSimulator, switched_on as through_time},
};
use serde_json::json;

use crate::{
    at_rest::jumping,
    bench::{Bench, SOON, Slow, at_rest, quantity, sample, switched_on},
};

/// The usual accuracy, and the coarser ones.
pub const ACCURACIES: [&str; 3] = [" trtol=1\n", " trtol=1 chgtol=1e-12\n", " trtol=1 chgtol=1e-11\n"];

type Answer = Result<Run, SimulatorError>;

fn nothing(log: &str) -> Run {
    Run { result: None, log: log.into() }
}

/// The steps got too short after this time in milliseconds.
pub fn gives_up(milliseconds: usize) -> Run {
    let time = format!("time = {milliseconds}e-3, timestep = 1.25e-19");
    nothing(&format!("doAnalyses: TRAN:  Timestep too small; {time}: trouble with node \"n1\"\n"))
}

fn finds_3_volts() -> Run {
    Run { result: Some(through_time(&[[3.0, 3.0], [5.0, 5.0]])), log: String::new() }
}

/// Finds something after so many tries. With each one it comes a millisecond further.
fn after(tries: usize) -> impl Fn(&str, &Stop) -> Answer {
    move |circuit, _| {
        let tried = ACCURACIES.iter().position(|accuracy| circuit.contains(accuracy)).unwrap();
        Ok(if tried < tries { gives_up(tried + 1) } else { finds_3_volts() })
    }
}

#[test]
fn t_simjob_18_what_the_simulator_gives_up_is_calculated_again_less_exactly() {
    for tries in 0..3 {
        let simulator = Arc::new(FakeSimulator::new(after(tries)));
        let state = Bench::new(simulator.clone()).simulate(switched_on()).state;
        let JobState::Done { measurements, less_exact, .. } = &state else { panic!("{state:?}") };
        assert_eq!(measurements[0].outcome, Outcome::Value(3.0));
        assert_eq!(*less_exact, NonZeroUsize::new(tries.min(1)));
        let circuits = simulator.circuits();
        let expected = ACCURACIES.map(|accuracy| circuits[0].replace(ACCURACIES[0], accuracy));
        assert_eq!(circuits, expected[..=tries], "nothing else differs");
    }
}

#[test]
fn t_simjob_18_when_it_always_gives_up_the_last_error_is_told() {
    let simulator = Arc::new(FakeSimulator::new(after(3)));
    let state = Bench::new(simulator.clone()).simulate(switched_on()).state;
    let JobState::Failed { error } = &state else { panic!("{state:?}") };
    assert_eq!((error.code, &error.details["time"]), (ErrorCode::NoSolution, &json!(3e-3)));
    assert_eq!(simulator.circuits().len(), 3);
}

#[test]
fn t_simjob_18_nothing_else_is_tried_again() {
    let calculation = Calculation::OverFrequency {
        from: quantity(1.0),
        to: quantity(1e5),
        points_per_decade: 1,
        input: "supply".into(),
    };
    let over_frequency = || TestSetup { calculation: calculation.clone(), measurements: Vec::new(), ..at_rest() };
    let singular = || Ok(nothing("Warning: singular matrix:  check node n1\n"));
    let at_once = "doAnalyses: TRAN:  Timestep too small; initial timepoint: trouble with node \"n1\"\n";
    let crash = SimulatorError::Failed { reason: "it needs too much memory".into(), log: String::new() };
    let cases: [(TestSetup, Answer, Result<ErrorCode, WhyStopped>); 7] = [
        (switched_on(), Err(SimulatorError::TooLate), Err(WhyStopped::TookTooLong)),
        (switched_on(), Err(crash), Ok(ErrorCode::SimulatorFailed)),
        (switched_on(), Ok(nothing("something else\n")), Ok(ErrorCode::SimulatorFailed)),
        (switched_on(), Ok(Run { result: Some(b"nonsense".to_vec()), ..nothing("") }), Ok(ErrorCode::SimulatorFailed)),
        // No accuracy plays a part before the first step.
        (switched_on(), Ok(nothing(at_once)), Ok(ErrorCode::NoSolution)),
        (at_rest(), singular(), Ok(ErrorCode::NoSolution)),
        (over_frequency(), singular(), Ok(ErrorCode::NoSolution)),
    ];
    for (setup, answer, expected) in cases {
        let what = format!("{answer:?}");
        let simulator = Arc::new(FakeSimulator::new(move |_, _| answer.clone()));
        let found = match Bench::new(simulator.clone()).simulate(setup).state {
            JobState::Failed { error } => Ok(error.code),
            JobState::Stopped { why, .. } => Err(why),
            other => panic!("{what}: {other:?}"),
        };
        assert_eq!((found, simulator.circuits().len()), (expected, 1), "{what}");
    }
}

fn wait_for_the_stop(stop: &Stop) -> Answer {
    while !stop.is_set() {
        thread::sleep(Duration::from_millis(5));
    }
    Err(SimulatorError::Stopped)
}

#[test]
fn t_simjob_18_each_run_of_a_sweep_decides_for_itself() {
    let sweep = json!({ "type": "sweep", "of": { "component": "R1" }, "values": { "list": [1000, 2000, 3000] } });
    let setup = TestSetup { variation: Some(serde_json::from_value(sweep).unwrap()), ..switched_on() };
    for is_stopped in [false, true] {
        let simulator = Arc::new(FakeSimulator::new(move |circuit, stop| {
            if circuit.contains("r1 n2 n1 2e3\n") && circuit.contains(ACCURACIES[0]) {
                return Ok(gives_up(1));
            }
            if is_stopped && circuit.contains("r1 n2 n1 3e3\n") { wait_for_the_stop(stop) } else { Ok(finds_3_volts()) }
        }));
        let bench = Bench::new(simulator.clone());
        let job = bench.start(setup.clone()).unwrap().job;
        while simulator.circuits().len() < 4 {
            thread::sleep(Duration::from_millis(5));
        }
        if is_stopped {
            bench.jobs.stop(job).unwrap();
        }
        let end = bench.wait(job);
        let (JobState::Done { less_exact, .. } | JobState::Stopped { less_exact, .. }) = end.state else {
            panic!("{end:?}")
        };
        assert_eq!(less_exact, NonZeroUsize::new(1));
        let runs = end.runs.unwrap();
        assert_eq!((runs.done, runs.failed), (if is_stopped { 2 } else { 3 }, 0));
        let accuracies = simulator.circuits().into_iter().filter(|circuit| circuit.contains(ACCURACIES[1]));
        assert_eq!((simulator.circuits().len(), accuracies.count()), (4, 1));
    }
}

#[test]
fn t_simjob_18_a_stop_ends_a_further_try() {
    let simulator = Arc::new(FakeSimulator::new(|circuit, stop| {
        if circuit.contains(ACCURACIES[0]) { Ok(gives_up(1)) } else { wait_for_the_stop(stop) }
    }));
    let bench = Bench::new(simulator.clone());
    let job = bench.start(switched_on()).unwrap().job;
    while simulator.circuits().len() < 2 {
        thread::sleep(Duration::from_millis(5));
    }
    bench.jobs.stop(job).unwrap();
    assert_eq!(bench.wait(job).state, JobState::stopped(WhyStopped::Asked));
    assert_eq!(simulator.circuits().len(), 2);
}

#[test]
fn t_simjob_18_all_tries_share_the_ten_minutes() {
    let simulator = Arc::new(Slow::new(|_| gives_up(1)));
    Bench::new(simulator.clone()).simulate(switched_on());
    let given = simulator.given();
    let least = |so_far: u32| Duration::from_secs(600) - so_far * Slow::NEEDS;
    assert_eq!((given.len(), given[0]), (3, least(0)));
    assert!(given[1] <= least(1) && given[2] <= least(2), "{given:?}");
}

#[test]
fn t_simjob_18_the_real_simulator_finishes_what_it_has_given_up() {
    for (capacitance, tries) in [("20f", 1), ("1p", 2)] {
        let real = SimulatorProgram::beside_current_exe().unwrap();
        let simulator = Arc::new(FakeSimulator::new(move |circuit, stop| real.run(circuit, SOON, stop)));
        let state = Bench::with(jumping(capacitance), simulator.clone()).simulate(switched_on()).state;
        let JobState::Done { measurements, less_exact, .. } = &state else { panic!("{state:?}") };
        let Outcome::Value(volts) = measurements[0].outcome else { panic!("{state:?}") };
        let after_a_time_constant = 2.5 * (1.0 - (-1f64).exp());
        assert!((volts - after_a_time_constant).abs() < 1e-3, "{volts}");
        assert_eq!((*less_exact, simulator.circuits().len()), (NonZeroUsize::new(1), tries + 1), "{capacitance}");
    }
}

/// How far the real simulator is off at most after so many tries, when a voltage jumps in front of a resistor with a
/// capacitance behind it. Their time constant is 1 µs. Compared with the jump.
fn largest_error(volts: f64, values: [&str; 2], tries: usize) -> f64 {
    const JUMP: f64 = 1e-3;
    let real = SimulatorProgram::beside_current_exe().unwrap();
    let simulator = FakeSimulator::new(move |circuit, stop| {
        let is_given_up = ACCURACIES[..tries].iter().any(|accuracy| circuit.contains(accuracy));
        if is_given_up { Ok(gives_up(1)) } else { real.run(circuit, SOON, stop) }
    });
    let mut sample = sample();
    for (component, value) in sample.circuit.components.iter_mut().zip(values) {
        Arc::make_mut(component).value = value.into();
    }
    let [low, high, delay, rise] = [0.0, volts, JUMP, 1e-9].map(quantity);
    let jump = Signal::Pulses { low, high, delay, rise: Some(rise), fall: None, width: None, period: None };
    let source = Source { gives: Supplied::Voltage(jump), ..at_rest().sources.remove(0) };
    let setup = TestSetup {
        sources: vec![source],
        calculation: Calculation::OverTime { duration: quantity(0.01), start: Start::FromZero, largest_step: None },
        measurements: Vec::new(),
        ..at_rest()
    };
    let bench = Bench::with(sample, Arc::new(simulator));
    let job = bench.simulate(setup).job;
    let part = Some([JUMP + 1e-9, JUMP + 1e-4]);
    let request = CurvesRequest { of: vec![Recorded::Net("OUT".into())], part, ..CurvesRequest::default() };
    let curve = bench.jobs.curves(job, &request).unwrap().curves.remove(0);
    let Shown::Points(points) = curve.shown else { panic!("{curve:?}") };
    let exact = |time: f64| 1.0 - (-(time - JUMP) / 1e-6).exp();
    points.iter().map(|[time, found]| (found / volts - exact(*time)).abs()).fold(0.0, f64::max)
}

#[test]
fn t_simjob_18_with_the_real_simulator_only_small_charges_are_less_exact() {
    let [small, very_small] = [["100k", "10p"], ["1M", "1p"]];
    for (volts, values, tries, expected) in [
        (5.0, small, 2, 0.0..0.005),
        (0.1, very_small, 0, 0.0..0.005),
        (0.1, very_small, 1, 0.02..0.04),
        (0.1, very_small, 2, 0.05..0.08),
    ] {
        let error = largest_error(volts, values, tries);
        assert!(expected.contains(&error), "{volts} V, {values:?}, {tries} times given up: {error}");
    }
}
