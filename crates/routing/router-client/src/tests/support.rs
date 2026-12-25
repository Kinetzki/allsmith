use std::{
    env, fs,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

use tempfile::TempDir;

use crate::{Limits, RouterProgram, Task, installation::Installation};

pub const LIMITS: Limits = Limits { narrowest_track: 120_000, copper_to_hole: 250_000, hole_to_hole: 250_500 };
pub const TASK: Task = Task { board: b"(pcb board)", limits: LIMITS };

/// Leaves a report with 3 open connections after 2 passes.
pub const REPORTS: &str = "@echo {\"board_statistics\":{\"connections\":{\"incomplete_count\":3}},\"phases\":{\"autorouter\":{\"passes_completed\":2}}}>report.json";

/// Runs for a minute with an open file. Another program does that for it, so that this one has to end, too.
pub const HANGS: &str = "@%SystemRoot%\\System32\\ping.exe -n 60 127.0.0.1 >held.txt";

/// A place of its own for the folders of the rounds, and a small program that stands in for the router.
pub struct Bench {
    pub place: TempDir,
    pub program: PathBuf,
}

impl Bench {
    /// The program runs these lines.
    pub fn new(lines: &[&str]) -> Self {
        let place = tempfile::tempdir().unwrap();
        let program = place.path().join("router.cmd");
        fs::write(&program, lines.join("\r\n") + "\r\n").unwrap();
        Self { place, program }
    }

    /// As when allsmith starts.
    pub fn router(&self) -> RouterProgram {
        let installed = Installation { program: self.program.clone(), arguments: Vec::new() };
        RouterProgram::working_in(installed, self.place.path().to_owned())
    }

    /// The folders of rounds that are there.
    pub fn folders(&self) -> Vec<PathBuf> {
        let entries = fs::read_dir(self.place.path()).unwrap().map(|entry| entry.unwrap().path());
        entries.filter(|path| *path != self.program).collect()
    }

    /// The one of a round whose program hangs, as soon as it does.
    pub fn folder_of_hanging(&self) -> PathBuf {
        let is_hanging = |folder: &PathBuf| folder.join("held.txt").exists();
        waited_for("the router to start", || self.folders().into_iter().find(is_hanging))
    }
}

/// The one that the build put beside this program.
pub fn real_router(temporary: &Path) -> RouterProgram {
    let installed = Installation::beside(&env::current_exe().unwrap());
    assert!(installed.program.exists(), "the router is missing; run scripts/fetch-router.ps1 and build again");
    RouterProgram::working_in(installed, temporary.to_owned())
}

pub fn waited_for<T>(what: &str, mut look: impl FnMut() -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        if let Some(found) = look() {
            return found;
        }
        assert!(start.elapsed() < Duration::from_secs(30), "waited in vain for {what}");
        thread::sleep(Duration::from_millis(10));
    }
}
