//! T-SIM-03: programs that do not do what they should.

use std::{fs, path::PathBuf, time::Duration};

use crate::{
    Run, SimulatorError, Stop,
    tests::{Bench, LONG},
};

/// A small program that stands in for the simulator and runs these lines.
fn played(lines: &[&str]) -> (tempfile::TempDir, Bench) {
    let installed = tempfile::tempdir().unwrap();
    let start = installed.path().join(r"share\ngspice\scripts");
    fs::create_dir_all(&start).unwrap();
    fs::write(start.join("spinit"), "").unwrap();
    let program = installed.path().join("simulator.cmd");
    fs::write(&program, lines.join("\r\n") + "\r\n").unwrap();
    let mut bench = Bench::new(installed.path().to_owned());
    bench.simulator.program = program;
    (installed, bench)
}

const RESULT: &str = "@echo volts>result.raw";
/// Names the working folder, and a file in it.
const LOG: &str = "@echo first>log.txt& echo Error in %CD%\\circuit.cir>>log.txt";

#[test]
fn t_sim_03_a_run_that_brings_nothing_usable_fails_with_a_reason_and_its_log() {
    for (name, lines, expected) in [
        ("exit code", vec![RESULT, LOG, "@exit 3"], "it ended with exit code 3"),
        ("crash", vec![RESULT, LOG, "@exit -1073741819"], "it crashed with exit code 0xC0000005"),
        ("no result", vec![LOG], "it ended without a result"),
    ] {
        let (_installed, bench) = played(&lines);
        let run = bench.run("a circuit", LONG, &Stop::default());
        let Err(SimulatorError::Failed { reason, log }) = run else { panic!("{name}: {run:?}") };
        assert_eq!(reason, expected);
        assert_eq!(log, "first\r\nError in ...\\circuit.cir\r\n", "{name}");
    }
}

#[test]
fn t_sim_03_a_simulator_that_gives_up_leaves_its_log() {
    let (_installed, bench) = played(&[RESULT, LOG, "@exit 1"]);
    let log = "first\r\nError in ...\\circuit.cir\r\n".to_owned();
    assert_eq!(bench.run("a circuit", LONG, &Stop::default()), Ok(Run { result: None, log }));
}

#[test]
fn t_sim_03_a_library_that_is_missing_says_what_to_do() {
    let (_installed, bench) = played(&["@exit -1073741515"]);
    let reason = "a library is missing; reinstall allsmith".to_owned();
    assert_eq!(bench.run("a circuit", LONG, &Stop::default()), Err(SimulatorError::Unavailable { reason }));
}

#[test]
fn t_sim_05_a_result_that_is_too_large_is_not_read() {
    let (_installed, mut bench) = played(&["@echo 1234567890>result.raw"]);
    bench.simulator.max_result = 10;
    let run = bench.run("a circuit", LONG, &Stop::default());
    assert!(matches!(&run, Err(SimulatorError::Failed { reason, .. }) if reason.contains("larger than")), "{run:?}");
    bench.simulator.max_result = 12;
    assert!(bench.run("a circuit", LONG, &Stop::default()).is_ok());
}

#[test]
fn a_folder_for_temporary_files_that_is_gone_is_a_failure() {
    let (_installed, bench) = played(&[RESULT]);
    let place = PathBuf::from(bench.place.path());
    fs::remove_dir(&place).unwrap();
    let run = crate::Simulator::run(&bench.simulator, "a circuit", Duration::ZERO, &Stop::default());
    assert!(matches!(run, Err(SimulatorError::Failed { .. })), "{run:?}");
    fs::create_dir(place).unwrap();
}
