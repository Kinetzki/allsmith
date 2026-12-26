use std::{
    env,
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    process::{Command, ExitStatus},
    time::{Duration, Instant},
};

use allsmith_helper_process::{
    Ending, Folder, Limits, Process, Stop, Turns, installed_beside, last_lines, private_folders, read_limited,
    remove_abandoned, without_folders,
};
use windows_sys::Win32::Foundation::{STATUS_DLL_NOT_FOUND, STATUS_ENTRYPOINT_NOT_FOUND};

use crate::{Run, Simulator, SimulatorError};

/// The name of its folder beside our programs, and in the names of the folders for its runs.
pub(crate) const HELPER: &str = "simulator";

const PROGRAM: &str = r"bin\ngspice.exe";
/// It reads this at each start. It names the others.
const START: &str = r"share\ngspice\scripts\spinit";

/// The files of a run.
const CIRCUIT: &str = "circuit.cir";
const RESULT: &str = "result.raw";
const LOG: &str = "log.txt";
/// What it does not write to its log.
const OUTPUT: &str = "output.txt";

/// A324.
const LIMITS: Limits = Limits { cores: None, memory: Some(2 << 30), alone: true };
const MAX_RESULT: u64 = 1_000_000_000;
const MAX_LOG: u64 = 1_000_000;

/// ngspice 47, as `scripts/fetch-simulator.ps1` builds it.
pub struct SimulatorProgram {
    /// With everything that belongs to it.
    installed: PathBuf,
    /// Where the folders of the runs are.
    temporary: PathBuf,
    turns: Turns,
}

impl SimulatorProgram {
    /// Uses the simulator installed next to the running program. Never read from settings.
    pub fn beside_current_exe() -> io::Result<Self> {
        Ok(Self::beside(&env::current_exe()?))
    }

    /// Uses the one next to this program. The path has to be absolute, because each run has a working folder of its
    /// own.
    ///
    /// Also removes what an earlier allsmith left behind when it crashed.
    pub fn beside(program: &Path) -> Self {
        Self::working_in(installed_beside(program, HELPER), env::temp_dir())
    }

    pub(crate) fn working_in(installed: PathBuf, temporary: PathBuf) -> Self {
        remove_abandoned(&temporary, HELPER);
        Self { installed, temporary, turns: Turns::default() }
    }

    fn start(&self, folder: &Folder, circuit: &str) -> Result<Process, SimulatorError> {
        let (output, errors) = write_files(folder, circuit).map_err(no_folder)?;
        let mut command = Command::new(self.installed.join(PROGRAM));
        // The names have no folder, so that the simulator never meets letters that it cannot read.
        command.current_dir(folder.path());
        command.env_clear().env("TEMP", folder.path()).env("TMP", folder.path());
        if let Some(windows) = env::var_os("SystemRoot") {
            command.env("SystemRoot", windows);
        }
        // Without -n it would read start-up files of the user.
        command.args(["-b", "-n", "-r", RESULT, "-o", LOG, CIRCUIT]).stdout(output).stderr(errors);
        Process::start(&mut command, LIMITS).map_err(|error| {
            SimulatorError::unavailable(format!("{error}; allow it in your security software, or reinstall allsmith"))
        })
    }
}

impl Simulator for SimulatorProgram {
    fn run(&self, circuit: &str, longest: Duration, stop: &Stop) -> Result<Run, SimulatorError> {
        let _turn = self.turns.next(stop).ok_or(SimulatorError::Stopped)?;
        if ![PROGRAM, START].iter().all(|file| self.installed.join(file).is_file()) {
            return Err(SimulatorError::unavailable("its files are missing; reinstall allsmith"));
        }
        let folder = Folder::new(&self.temporary, HELPER).map_err(no_folder)?;
        let start = Instant::now();
        // Dropped before the folder, which cannot be removed as long as the simulator has files open.
        let mut process = self.start(&folder, circuit)?;
        let ending = process.wait(longest, stop);
        drop(process);
        let run = match ending {
            Ok(Ending::Stopped) => return Err(SimulatorError::Stopped),
            Ok(Ending::TooLate) => Err(SimulatorError::failed("it did not end in time")),
            Ok(Ending::Exited(status)) => ended(status).and_then(|has_result| self.read(&folder, has_result)),
            Err(error) => Err(SimulatorError::failed(format!("nobody knows whether it still runs: {error}"))),
        };
        let seconds = start.elapsed().as_secs_f32();
        match &run {
            Ok(run) => {
                let bytes = run.result.as_ref().map(Vec::len);
                tracing::info!(seconds, bytes, "a run of the simulator is over");
            }
            Err(error) => {
                let output = self.readable(&folder, OUTPUT);
                tracing::error!(seconds, %error, output, "a run of the simulator failed");
            }
        }
        run
    }
}

impl SimulatorProgram {
    fn read(&self, folder: &Folder, has_result: bool) -> Result<Run, SimulatorError> {
        let log = self.readable(folder, LOG);
        if !has_result {
            return Ok(Run { result: None, log });
        }
        match read_limited(&folder.file(RESULT), MAX_RESULT) {
            Ok(Some(result)) => Ok(Run { result: Some(result), log }),
            Ok(None) => Err(SimulatorError::failed("its result is larger than 1 GB")),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                Err(SimulatorError::failed("it ended without a result"))
            }
            Err(error) => Err(SimulatorError::failed(format!("its result cannot be read: {error}"))),
        }
    }

    /// One of its texts, without the folders of the user. Nothing when it is not there.
    fn readable(&self, folder: &Folder, name: &str) -> String {
        let text = last_lines(&folder.file(name), MAX_LOG).unwrap_or_default();
        without_folders(&text, &private_folders([&*self.installed, folder.path()].into_iter()))
    }
}

/// Gives back the file for what it says, once for each of its streams.
fn write_files(folder: &Folder, circuit: &str) -> io::Result<(File, File)> {
    fs::write(folder.file(CIRCUIT), circuit)?;
    let output = File::create(folder.file(OUTPUT))?;
    Ok((output.try_clone()?, output))
}

fn no_folder(error: io::Error) -> SimulatorError {
    SimulatorError::failed(format!("its files cannot be written to the folder for temporary files: {error}"))
}

/// Whether it left a result. With exit code 1 it gave up, and its log says why.
fn ended(status: ExitStatus) -> Result<bool, SimulatorError> {
    match status.code() {
        Some(0) => Ok(true),
        Some(1) => Ok(false),
        Some(STATUS_DLL_NOT_FOUND | STATUS_ENTRYPOINT_NOT_FOUND) => {
            Err(SimulatorError::unavailable("a library is missing; reinstall allsmith"))
        }
        // Windows gives crashes numbers that everyone knows as hexadecimal ones.
        Some(code) if code < 0 => Err(SimulatorError::failed(format!("it crashed with exit code {code:#010X}"))),
        Some(code) => Err(SimulatorError::failed(format!("it ended with exit code {code}"))),
        None => Err(SimulatorError::failed("it ended without an exit code")),
    }
}
