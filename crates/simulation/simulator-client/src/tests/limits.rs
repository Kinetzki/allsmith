//! The real simulator with circuits that are too much for it.

use std::{
    fmt::Write,
    thread,
    time::{Duration, Instant},
};

use crate::{
    Simulator, SimulatorError, Stop,
    tests::{Bench, LONG, RC},
};

const SOON: Duration = Duration::from_secs(1);

/// It takes about half a minute for this. For more steps it would want so much memory that it might not begin.
fn endless() -> String {
    RC.replace(".tran 5e-6 5e-3 0 5e-6", ".tran 1e-6 20 0 1e-6")
}

/// Returns once this file of the run has so many bytes. The simulator itself makes the files for its log and its result.
///
/// Windows needs about a second to start all the simulators of these tests, so no time is measured before that.
fn wait_for(bench: &Bench, file: &str, bytes: u64) {
    let start = Instant::now();
    let is_there = || {
        let mut sizes = bench.folders().into_iter().filter_map(|folder| folder.join(file).metadata().ok());
        sizes.any(|file| file.len() >= bytes)
    };
    while !is_there() {
        assert!(start.elapsed() < LONG, "waited in vain for {file}");
        thread::sleep(Duration::from_millis(5));
    }
}

fn stopped_at(file: &str, bytes: u64) {
    let (bench, stop) = (Bench::real(), Stop::default());
    thread::scope(|scope| {
        let run = scope.spawn(|| bench.simulator.run(&endless(), LONG, &stop));
        wait_for(&bench, file, bytes);
        let start = Instant::now();
        stop.set();
        assert_eq!(run.join().unwrap(), Err(SimulatorError::Stopped));
        assert!(start.elapsed() < SOON);
        assert!(bench.folders().is_empty(), "Windows would not remove a folder that a program works in");
    });
    assert_eq!(bench.run(RC, LONG, &stop), Err(SimulatorError::Stopped), "it is still set");
}

#[test]
fn t_sim_04_a_stop_right_after_the_start_ends_the_simulator() {
    stopped_at("log.txt", 0);
}

#[test]
fn t_sim_04_a_stop_while_it_writes_ends_the_simulator() {
    stopped_at("result.raw", 1_000_000);
}

#[test]
fn t_sim_05_a_simulator_without_an_end_is_ended_when_its_time_is_over() {
    const LONGEST: Duration = Duration::from_millis(500);
    let bench = Bench::real();
    thread::scope(|scope| {
        let run = scope.spawn(|| bench.simulator.run(&endless(), LONGEST, &Stop::default()));
        wait_for(&bench, "log.txt", 0);
        let start = Instant::now();
        assert_eq!(run.join().unwrap(), Err(SimulatorError::TooLate));
        assert!(start.elapsed() < LONGEST + SOON);
    });
}

fn reason(bench: &Bench, circuit: &str) -> String {
    match bench.run(circuit, LONG, &Stop::default()) {
        Err(SimulatorError::Failed { reason, .. }) => reason,
        other => panic!("{other:?}"),
    }
}

#[test]
fn t_sim_05_a_result_that_grows_too_large_ends_the_simulator() {
    let mut bench = Bench::real();
    assert_eq!(bench.simulator.max_result, 1_000_000_000);
    bench.simulator.max_result = 1_000_000;
    assert_eq!(reason(&bench, &endless()), "its result is larger than 0.001 GB");
}

#[test]
fn t_sim_05_more_steps_than_the_computer_has_memory_for_are_not_begun() {
    let circuit = RC.replace(".tran 5e-6 5e-3 0 5e-6", ".tran 1e-6 1e9 0 1e-6");
    assert_eq!(reason(&Bench::real(), &circuit), "this computer does not have enough free memory for it");
}

#[test]
fn t_sim_05_a_circuit_that_needs_too_much_memory_ends_the_simulator() {
    let mut circuit = String::from("* allsmith\nv1 n1 0 dc 5e0\n");
    for number in 1..=200_000 {
        writeln!(circuit, "r{number} n{number} n{} 1e3", number + 1).unwrap();
    }
    circuit.push_str(".save v(n2)\n.op\n.end\n");
    let mut bench = Bench::real();
    assert_eq!(bench.simulator.max_memory, 2_000_000_000);
    bench.simulator.max_memory = 60_000_000;
    assert_eq!(reason(&bench, &circuit), "it needed more than 0.06 GB of memory");
}
