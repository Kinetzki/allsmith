//! The supervisor against programs that misbehave, and with the real simulator.

mod failures;
mod limits;
mod real;

use std::{env, fs, path::PathBuf, time::Duration};

use allsmith_helper_process::installed_beside;
use tempfile::TempDir;

use crate::{Run, Simulator, SimulatorError, SimulatorProgram, Stop, program::HELPER};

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

/// The one that the build put beside this program.
fn installed() -> PathBuf {
    let installed = installed_beside(&env::current_exe().unwrap(), HELPER);
    assert!(installed.exists(), "the simulator is missing; run scripts/fetch-simulator.ps1 and build again");
    installed
}

/// With a place of its own for the folders of the runs.
struct Bench {
    place: TempDir,
    simulator: SimulatorProgram,
}

impl Bench {
    fn new(installed: PathBuf) -> Self {
        let place = tempfile::tempdir().unwrap();
        let simulator = SimulatorProgram::working_in(installed, place.path().to_owned());
        Self { place, simulator }
    }

    fn real() -> Self {
        Self::new(installed())
    }

    /// Makes sure that nothing stays. Windows would not remove a folder while a program has a file there open.
    fn run(&self, circuit: &str, longest: Duration, stop: &Stop) -> Result<Run, SimulatorError> {
        let run = self.simulator.run(circuit, longest, stop);
        assert_eq!(self.folders(), Vec::<PathBuf>::new());
        run
    }

    fn folders(&self) -> Vec<PathBuf> {
        fs::read_dir(self.place.path()).unwrap().map(|entry| entry.unwrap().path()).collect()
    }
}
