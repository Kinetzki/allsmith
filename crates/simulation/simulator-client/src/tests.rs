//! The supervisor with the real simulator, as the build put it beside this program.

use std::{env, fs, path::PathBuf, time::Duration};

use allsmith_helper_process::installed_beside;

use crate::{Simulator, SimulatorError, SimulatorProgram, Stop, program::HELPER};

const LONG: Duration = Duration::from_secs(30);

const RC: &str = "\
* allsmith
r1 n2 n1 1e3
c2 n1 0 1e-6
v1 n2 0 dc 5e0
.save v(n1)
.save v(n2)
.tran 5e-6 5e-3 0 5e-6 uic
.end
";

fn installed() -> PathBuf {
    let installed = installed_beside(&env::current_exe().unwrap(), HELPER);
    assert!(installed.exists(), "the simulator is missing; run scripts/fetch-simulator.ps1 and build again");
    installed
}

#[test]
fn t_sim_01_the_real_simulator_leaves_a_result_and_nothing_else() {
    let place = tempfile::tempdir().unwrap();
    let simulator = SimulatorProgram::working_in(installed(), place.path().to_owned());
    let run = simulator.run(RC, LONG, &Stop::default()).unwrap();
    let result = run.result.unwrap();
    let header = String::from_utf8_lossy(&result[..300]);
    assert!(header.contains("Plotname: Transient Analysis\nFlags: real\nNo. Variables: 3\n"), "{header}");
    assert!(run.log.contains("No. of Data Rows"), "{}", run.log);
    assert_eq!(fs::read_dir(place.path()).unwrap().count(), 0);
}

/// These come with its files of models, which it only finds when its own folder is in order.
#[test]
fn the_simulator_finds_its_models() {
    let place = tempfile::tempdir().unwrap();
    let simulator = SimulatorProgram::working_in(installed(), place.path().to_owned());
    let circuit = "\
* allsmith
v1 n1 0 dc 2
e1 n2 0 poly(1) n1 0 1 0 3
r1 n2 0 1e3
a1 n1 n3 double
.model double gain(gain=2)
r2 n3 0 1e3
.save v(n2) v(n3)
.op
.end
";
    let result = simulator.run(circuit, LONG, &Stop::default()).unwrap().result.unwrap();
    let numbers = result[result.len() - 16..].as_chunks().0.iter().copied().map(f64::from_le_bytes);
    assert_eq!(numbers.map(|volts| (volts * 1e6).round() / 1e6).collect::<Vec<_>>(), [13.0, 4.0]);
}

#[test]
fn t_sim_02_a_missing_simulator_says_what_to_do() {
    let place = tempfile::tempdir().unwrap();
    let simulator = SimulatorProgram::working_in(place.path().join(HELPER), place.path().to_owned());
    let reason = "its files are missing; reinstall allsmith".to_owned();
    assert_eq!(simulator.run(RC, LONG, &Stop::default()), Err(SimulatorError::Unavailable { reason }));
}
