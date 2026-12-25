use std::{
    env, fs,
    fs::File,
    io,
    path::{Path, PathBuf},
    process::{Command, ExitStatus},
    sync::{Mutex, MutexGuard, TryLockError},
    thread,
    time::{Duration, Instant},
};

use serde_json::json;
use windows_sys::Win32::Foundation::{STATUS_DLL_NOT_FOUND, STATUS_ENTRYPOINT_NOT_FOUND};

use crate::{
    Limits, Round, Router, RouterError, Stop, Task, cores,
    folder::{JobFolder, remove_abandoned},
    installation::Installation,
    output::{last_lines, private_folders, read_limited, without_folders},
    process::{Ending, PAUSE, Process},
    report::Report,
};

/// The files of a round. The router also looks for files that are named like the board, so the others are not.
const BOARD: &str = "board.dsn";
const RULES: &str = "rules.kicad_pro";
const LAST: &str = "last.ses";
const RESULT: &str = "result.ses";
const REPORT: &str = "report.json";
const LOG: &str = "log.txt";

/// The router looks at the clock only now and then. After this it is taken for dead.
pub(crate) const GRACE: Duration = Duration::from_secs(10);

/// A result for a board with as many tracks and vias as there can be stays below.
const MAX_RESULT: u64 = 50_000_000;
const MAX_REPORT: u64 = 1_000_000;
/// Of the router's log that gets into ours.
const MAX_LOG: u64 = 4_000;

/// At each start the router asks for a newer version, and no setting keeps it from that. It is sent to a port of this
/// computer where nobody answers (F18).
const CLOSED_PORT: u16 = 9;

/// Freerouting 2.6.0.
pub struct RouterProgram {
    installed: Installation,
    /// Where the folders of the rounds are.
    temporary: PathBuf,
    pub(crate) proxy_port: u16,
    running: Mutex<()>,
}

impl RouterProgram {
    /// Uses the router installed next to the running program. Never read from settings.
    pub fn beside_current_exe() -> io::Result<Self> {
        Ok(Self::beside(&env::current_exe()?))
    }

    /// Uses the one next to this program. The path has to be absolute, because each round has a working folder of its
    /// own.
    ///
    /// Also removes what an earlier allsmith left behind when it crashed.
    pub fn beside(program: &Path) -> Self {
        Self::working_in(Installation::beside(program), env::temp_dir())
    }

    pub(crate) fn working_in(installed: Installation, temporary: PathBuf) -> Self {
        remove_abandoned(&temporary);
        Self { installed, temporary, proxy_port: CLOSED_PORT, running: Mutex::new(()) }
    }

    /// Waits until no other round is running.
    fn turn(&self, stop: &Stop) -> Result<MutexGuard<'_, ()>, RouterError> {
        loop {
            match self.running.try_lock() {
                _ if stop.is_set() => return Err(RouterError::Stopped),
                Ok(turn) => return Ok(turn),
                Err(TryLockError::Poisoned(turn)) => return Ok(turn.into_inner()),
                Err(TryLockError::WouldBlock) => thread::sleep(PAUSE),
            }
        }
    }

    pub(crate) fn start(
        &self,
        folder: &JobFolder,
        task: &Task,
        last: Option<&[u8]>,
        time: Duration,
    ) -> Result<Process, RouterError> {
        let (output, errors) = write_files(folder, task, last).map_err(no_folder)?;
        let cores = cores::for_router().unwrap_or_default();
        let mut command = self.command(folder.path(), task, last.is_none(), time, cores);
        Process::start(command.stdout(output).stderr(errors), cores)
            .map_err(|error| unavailable(format!("{error}; allow it in your security software, or reinstall allsmith")))
    }

    fn command(&self, folder: &Path, task: &Task, is_first: bool, time: Duration, cores: Option<usize>) -> Command {
        let um = |nm: i64| nm as f64 / 1000.0;
        let Limits { copper_to_hole, hole_to_hole, .. } = task.limits;
        let mut command = Command::new(&self.installed.program);
        // The names have no folder, so that they never get too long.
        command.current_dir(folder);
        command.env_clear().env("TEMP", folder).env("TMP", folder);
        if let Some(windows) = env::var_os("SystemRoot") {
            command.env("SystemRoot", windows);
        }
        // Java only heeds these before the name of its program.
        for kind in ["http", "https"] {
            command.arg(format!("-D{kind}.proxyHost=127.0.0.1"));
            command.arg(format!("-D{kind}.proxyPort={}", self.proxy_port));
        }
        command.args(&self.installed.arguments);
        command.args([
            "--gui.enabled=false",
            "--api_server.enabled=false",
            "--mcp_server.enabled=false",
            "--mcp_server.stdio=false",
            "--usage_and_diagnostic_data.disable_analytics=true",
            "--logging.file.enabled=false",
            "--user_data_path=settings",
        ]);
        let threads = cores.map_or(1, usize::count_ones);
        command.arg(format!("--router.max_threads={threads}"));
        command.arg(format!("--router.job_timeout={}", clock(time)));
        command.arg(format!("--router.result_json={REPORT}"));
        command.arg(format!("--router.hole_clearance_um={}", um(copper_to_hole)));
        command.arg(format!("--router.hole_to_hole_um={}", um(hole_to_hole)));
        // With any other value it would replace the distance to the edge that the board's file has.
        command.arg("--router.copper_to_edge_clearance_um=250");
        if !is_first {
            command.arg("--router.fanout.enabled=false");
        }
        let last = if is_first { String::new() } else { format!("+{LAST}") };
        command.arg("-de").arg(format!("{BOARD}+{RULES}{last}")).arg("-do").arg(RESULT);
        command
    }
}

impl Router for RouterProgram {
    fn round(&self, task: &Task, last: Option<&[u8]>, time: Duration, stop: &Stop) -> Result<Round, RouterError> {
        let _turn = self.turn(stop)?;
        if self.installed.files().any(|file| !file.is_file()) {
            return Err(unavailable("its files are missing; reinstall allsmith"));
        }
        let folder = JobFolder::new(&self.temporary).map_err(no_folder)?;
        let start = Instant::now();
        // Dropped before the folder, which cannot be removed as long as the router has files open.
        let mut process = self.start(&folder, task, last, time)?;
        let ending = process.wait(time.saturating_add(GRACE), stop);
        drop(process);
        let result = match ending {
            Ok(Ending::Stopped) => return Err(RouterError::Stopped),
            Ok(Ending::TooLate) => Err(RouterError::failed("it did not end in time")),
            Ok(Ending::Exited(status)) if !status.success() => Err(ended(status)),
            Ok(Ending::Exited(_)) => read_results(&folder),
            Err(error) => Err(RouterError::failed(format!("nobody knows whether it still runs: {error}"))),
        };
        let seconds = start.elapsed().as_secs_f32();
        match &result {
            Ok(Round { open, passes, .. }) => tracing::info!(seconds, open, passes, "a round of the router is over"),
            Err(error) => {
                let output = last_lines(&folder.file(LOG), MAX_LOG).unwrap_or_default();
                let output = without_folders(
                    &output,
                    &private_folders(self.installed.files().filter_map(Path::parent).chain([folder.path()])),
                );
                tracing::error!(seconds, %error, output, "a round of the router failed");
            }
        }
        result
    }
}

/// Gives back the file for the router's output, once for each of its streams.
fn write_files(folder: &JobFolder, task: &Task, last: Option<&[u8]>) -> io::Result<(File, File)> {
    fs::write(folder.file(BOARD), task.board)?;
    // The router has no setting for the narrowest track, but it takes it from a project of KiCad.
    let narrowest = task.limits.narrowest_track as f64 / 1e6;
    let rules = json!({ "board": { "design_settings": { "rules": { "min_track_width": narrowest } } } });
    fs::write(folder.file(RULES), rules.to_string())?;
    if let Some(last) = last {
        fs::write(folder.file(LAST), last)?;
    }
    let log = File::create(folder.file(LOG))?;
    Ok((log.try_clone()?, log))
}

fn read_results(folder: &JobFolder) -> Result<Round, RouterError> {
    let read = |name: &str, limit: u64, what: &str| match read_limited(&folder.file(name), limit) {
        Ok(Some(content)) if content.is_empty() => Err(RouterError::failed(format!("its {what} is empty"))),
        Ok(Some(content)) => Ok(content),
        Ok(None) => Err(RouterError::failed(format!("its {what} is larger than {} MB", limit / 1_000_000))),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            Err(RouterError::failed(format!("it ended without a {what}")))
        }
        Err(error) => Err(RouterError::failed(format!("its {what} cannot be read: {error}"))),
    };
    let result = read(RESULT, MAX_RESULT, "result")?;
    let report = Report::read(&read(REPORT, MAX_REPORT, "report")?);
    let report = report.ok_or_else(|| RouterError::failed("its report does not say how many connections are open"))?;
    Ok(Round { result, open: report.open(), passes: report.passes() })
}

fn no_folder(error: io::Error) -> RouterError {
    RouterError::failed(format!("its files cannot be written to the folder for temporary files: {error}"))
}

fn unavailable(reason: impl Into<String>) -> RouterError {
    RouterError::Unavailable { reason: reason.into() }
}

fn ended(status: ExitStatus) -> RouterError {
    match status.code() {
        Some(STATUS_DLL_NOT_FOUND | STATUS_ENTRYPOINT_NOT_FOUND) => {
            unavailable("a library is missing; reinstall allsmith")
        }
        // Java gives up like this when it does not find its own files, which happens in a folder whose name has
        // characters that the language of Windows lacks. The router itself only ends with 0 or 1.
        Some(2) => unavailable(
            "Java does not find its files; move allsmith to a folder whose path has only letters of this computer's \
             language, or choose another folder when installing",
        ),
        // Windows gives crashes numbers that everyone knows as hexadecimal ones.
        Some(code) if code < 0 => RouterError::failed(format!("it crashed with exit code {code:#010X}")),
        Some(code) => RouterError::failed(format!("it ended with exit code {code}")),
        None => RouterError::failed("it ended without an exit code"),
    }
}

/// As hours, minutes and seconds.
fn clock(time: Duration) -> String {
    let seconds = time.as_millis().div_ceil(1000).max(1);
    format!("{:02}:{:02}:{:02}", seconds / 3600, seconds / 60 % 60, seconds % 60)
}
