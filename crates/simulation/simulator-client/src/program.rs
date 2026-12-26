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
const MAX_MEMORY: usize = 2_000_000_000;
const MAX_RESULT: u64 = 1_000_000_000;
const MAX_LOG: u64 = 1_000_000;

/// How often somebody looks how large the result has become.
const LOOK: Duration = Duration::from_millis(250);

/// It says this when the path of its own folder has letters that it cannot use, and goes on without its models.
const LOST: &str = "can't find the initialization file";
/// It says this when it expects to need more memory than the computer has left, and does not begin.
const NO_ROOM: &str = "is more than the memory available";

/// ngspice 47, as `scripts/fetch-simulator.ps1` builds it.
pub struct SimulatorProgram {
    /// With everything that belongs to it.
    installed: PathBuf,
    pub(crate) program: PathBuf,
    /// Where the folders of the runs are.
    temporary: PathBuf,
    pub(crate) max_memory: usize,
    pub(crate) max_result: u64,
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
        let program = installed.join(PROGRAM);
        let (max_memory, max_result) = (MAX_MEMORY, MAX_RESULT);
        Self { installed, program, temporary, max_memory, max_result, turns: Turns::default() }
    }

    pub(crate) fn command(&self, folder: &Folder) -> Command {
        let mut command = Command::new(&self.program);
        // The names have no folder, so that the simulator never meets letters that it cannot read.
        command.current_dir(folder.path());
        command.env_clear().env("TEMP", folder.path()).env("TMP", folder.path());
        if let Some(windows) = env::var_os("SystemRoot") {
            command.env("SystemRoot", windows);
        }
        // Without -n it would read start-up files of the user.
        command.args(["-b", "-n", "-r", RESULT, "-o", LOG, CIRCUIT]);
        command
    }

    fn start(&self, folder: &Folder, circuit: &str) -> Result<Process, SimulatorError> {
        let (output, errors) = write_files(folder, circuit).map_err(no_folder)?;
        let limits = Limits { cores: None, memory: Some(self.max_memory), alone: true };
        Process::start(self.command(folder).stdout(output).stderr(errors), limits).map_err(|error| {
            SimulatorError::unavailable(format!("{error}; allow it in your security software, or reinstall allsmith"))
        })
    }

    /// Until it ends by itself, or has to be ended.
    fn watch(
        &self,
        process: &mut Process,
        folder: &Folder,
        longest: Duration,
        stop: &Stop,
    ) -> Result<ExitStatus, SimulatorError> {
        let start = Instant::now();
        let result = folder.file(RESULT);
        loop {
            let left = longest.saturating_sub(start.elapsed());
            match process.wait(LOOK.min(left), stop) {
                Ok(Ending::Exited(status)) => return Ok(status),
                Ok(Ending::Stopped) => return Err(SimulatorError::Stopped),
                Ok(Ending::OutOfMemory) => {
                    let memory = gigabytes(self.max_memory as u64);
                    return Err(SimulatorError::failed(format!("it needed more than {memory} GB of memory")));
                }
                Ok(Ending::TooLate) if left.is_zero() => return Err(SimulatorError::TooLate),
                Ok(Ending::TooLate) => {}
                Err(error) => {
                    return Err(SimulatorError::failed(format!("nobody knows whether it still runs: {error}")));
                }
            }
            if fs::metadata(&result).is_ok_and(|file| file.len() > self.max_result) {
                return Err(self.too_large());
            }
        }
    }

    fn too_large(&self) -> SimulatorError {
        SimulatorError::failed(format!("its result is larger than {} GB", gigabytes(self.max_result)))
    }
}

fn gigabytes(bytes: u64) -> f64 {
    bytes as f64 / 1e9
}

impl Simulator for SimulatorProgram {
    fn run(&self, circuit: &str, longest: Duration, stop: &Stop) -> Result<Run, SimulatorError> {
        let _turn = self.turns.next(stop).ok_or(SimulatorError::Stopped)?;
        if !self.program.is_file() || !self.installed.join(START).is_file() {
            return Err(SimulatorError::unavailable("its files are missing; reinstall allsmith"));
        }
        let folder = Folder::new(&self.temporary, HELPER).map_err(no_folder)?;
        let start = Instant::now();
        // Dropped before the folder, which cannot be removed as long as the simulator has files open.
        let mut process = self.start(&folder, circuit)?;
        let ending = self.watch(&mut process, &folder, longest, stop);
        drop(process);
        let run = ending.and_then(ended).and_then(|has_result| self.read(&folder, has_result));
        let run = run.map_err(|error| match error {
            SimulatorError::Failed { reason, .. } => {
                SimulatorError::Failed { reason, log: self.readable(&folder, LOG) }
            }
            other => other,
        });
        let seconds = start.elapsed().as_secs_f32();
        match &run {
            Ok(run) => {
                let bytes = run.result.as_ref().map(Vec::len);
                tracing::info!(seconds, bytes, "a run of the simulator is over");
            }
            Err(SimulatorError::Stopped) => tracing::info!(seconds, "a run of the simulator was stopped"),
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
        if log.contains(LOST) {
            return Err(SimulatorError::unavailable(
                "it does not find its files; move allsmith to a folder whose path has only letters of this computer's \
                 language, or choose another folder when installing",
            ));
        }
        if log.contains(NO_ROOM) {
            return Err(SimulatorError::failed("this computer does not have enough free memory for it"));
        }
        if !has_result {
            return Ok(Run { result: None, log });
        }
        match read_limited(&folder.file(RESULT), self.max_result) {
            Ok(Some(result)) => Ok(Run { result: Some(result), log }),
            Ok(None) => Err(self.too_large()),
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
