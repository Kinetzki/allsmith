//! T-SIMJOB-10 to T-SIMJOB-12: one simulation at a time, and none forever.

use std::{
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

use allsmith_electronics_model::TestSetup;
use allsmith_session::{Actor, ErrorCode};
use allsmith_simulation_jobs::{JobState, WhyStopped};
use allsmith_simulator_client::{
    Run, SimulatorError,
    testing::{FakeSimulator, at_rest as volts_at_rest},
};

use crate::bench::{Bench, at_rest, supply};

const STOPPED: JobState = JobState::stopped(WhyStopped::Asked);
const AT_ONCE: Duration = Duration::from_secs(1);

/// The text for the simulator shows which one it is.
fn with(volts: f64) -> TestSetup {
    TestSetup { sources: vec![supply("supply", "VIN", None, volts)], ..at_rest() }
}

#[test]
fn t_simjob_10_simulations_wait_and_run_in_their_order() {
    let next = Arc::new(Mutex::new(()));
    let gate = Arc::clone(&next);
    let simulator = Arc::new(FakeSimulator::new(move |_, _| {
        drop(gate.lock().unwrap());
        Ok(Run { result: Some(volts_at_rest(&[4.5, 5.0])), log: String::new() })
    }));
    let bench = Bench::new(simulator.clone());
    let closed = next.lock().unwrap();
    let started: Vec<_> = (1..=9).map(|volts| bench.start(with(f64::from(volts))).unwrap()).collect();
    assert_eq!(started[0].state, JobState::Running);
    assert!(started[1..].iter().all(|report| report.state == JobState::Waiting));
    assert_eq!(bench.start(at_rest()).unwrap_err().code, ErrorCode::SimulatorBusy, "the tenth");

    bench.jobs.stop(started[4].job).unwrap();
    assert_eq!(bench.state(started[4].job), STOPPED, "one that waits is over at once");
    assert_eq!(bench.state(started[0].job), JobState::Running);
    bench.start(with(10.0)).expect("there is room again");
    drop(closed);
    for (index, report) in started.iter().enumerate().filter(|(index, _)| *index != 4) {
        assert!(matches!(bench.wait(report.job).state, JobState::Done { .. }), "{index}");
    }
    let after = bench.start(with(11.0)).unwrap().job;
    bench.wait(after);
    let supplies = |circuit: String| circuit.lines().find(|line| line.starts_with("v1 ")).unwrap().to_owned();
    let order: Vec<String> = simulator.circuits().into_iter().map(supplies).collect();
    let expected = ["1e0", "2e0", "3e0", "4e0", "6e0", "7e0", "8e0", "9e0", "1e1", "1.1e1"];
    assert_eq!(order, expected.map(|volts| format!("v1 n2 0 dc {volts}")));
}

#[test]
fn t_simjob_11_a_simulation_is_stopped_within_a_second_and_only_once() {
    let bench = Bench::new(Arc::new(FakeSimulator::endless()));
    for actor in [Actor::User, Actor::Agent] {
        let job = bench.start_by(actor, at_rest()).unwrap().job;
        thread::sleep(Duration::from_millis(20));
        assert_eq!(bench.state(job), JobState::Running);
        let start = Instant::now();
        bench.jobs.stop(job).unwrap();
        let end = bench.wait(job);
        assert!(start.elapsed() < AT_ONCE);
        assert_eq!(end.state, STOPPED);
        bench.jobs.stop(job).unwrap();
        assert_eq!(bench.wait(job), end);
    }
    let bench = Bench::new(Arc::new(FakeSimulator::at_rest(&[4.5, 5.0])));
    let done = bench.simulate(at_rest());
    bench.jobs.stop(done.job).unwrap();
    assert_eq!(bench.wait(done.job), done, "what is done stays done");
}

#[test]
fn t_simjob_11_only_simulations_of_agents_end_when_agents_are_locked_out() {
    let bench = Bench::new(Arc::new(FakeSimulator::endless()));
    let of = |actor| bench.start_by(actor, at_rest()).unwrap().job;
    let [first, of_user, last] = [of(Actor::Agent), of(Actor::User), of(Actor::Agent)];
    bench.jobs.stop_for_agents();
    assert_eq!((bench.wait(first).state, bench.wait(last).state), (STOPPED, STOPPED));
    assert!(!bench.state(of_user).is_over());
}

#[test]
fn t_simjob_12_a_simulation_that_takes_longer_than_ten_minutes_is_stopped_with_the_reason() {
    for (minutes, expected) in [(10, None), (11, Some(WhyStopped::TookTooLong))] {
        let simulator = FakeSimulator::at_rest(&[4.5, 5.0]).that_needs(Duration::from_secs(minutes * 60));
        let state = Bench::new(Arc::new(simulator)).simulate(at_rest()).state;
        match expected {
            Some(why) => assert_eq!(state, JobState::stopped(why)),
            None => assert!(matches!(state, JobState::Done { .. }), "{state:?}"),
        }
    }
}

#[test]
fn a_simulation_that_panics_does_not_hold_up_the_next_one() {
    let answers = Mutex::new(vec![Err(SimulatorError::Stopped), Ok(())]);
    let simulator = FakeSimulator::new(move |_, _| {
        let answer = answers.lock().unwrap().remove(0);
        assert!(answer.is_ok(), "the played simulator panics here on purpose");
        answer.map(|()| Run { result: Some(volts_at_rest(&[4.5, 5.0])), log: String::new() })
    });
    let bench = Bench::new(Arc::new(simulator));
    let JobState::Failed { error } = bench.simulate(at_rest()).state else { panic!("it has a result") };
    assert_eq!(error.code, ErrorCode::Internal);
    assert!(matches!(bench.simulate(at_rest()).state, JobState::Done { .. }));
}
