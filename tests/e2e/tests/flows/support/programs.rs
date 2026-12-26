//! An app that can be killed, and the programs that others have started.

use std::{
    env,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use super::built;

const FOLDER_VARIABLE: &str = "ALLSMITH_TEST_APP_FOLDER";
const AT_WORK: &str = "the app is at work";

/// Runs the ignored test with this name in its own process, as the app. Returns once that is at work.
pub fn start_app(test: &str, folder: &Path) -> Child {
    let mut app = Command::new(env::current_exe().unwrap())
        .args(["--exact", test, "--ignored", "--nocapture"])
        .env(FOLDER_VARIABLE, folder)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(app.stdout.take().unwrap()).lines();
    assert!(lines.any(|line| line.unwrap().contains(AT_WORK)), "the app ended early");
    app
}

/// The project of the app that this process plays, if it does.
pub fn app_folder() -> Option<PathBuf> {
    env::var_os(FOLDER_VARIABLE).map(PathBuf::from)
}

pub fn work_until_killed() {
    println!("{AT_WORK}");
    thread::sleep(Duration::from_secs(60));
}

/// How many simulators run that this process has started. It may have ended itself.
pub fn simulators_of(parent: u32) -> u32 {
    let script = "$found = Get-CimInstance Win32_Process -Filter \"ParentProcessId = $env:STARTED_BY\" | Where-Object { \
                  \"$($_.ExecutablePath)\".StartsWith($env:STARTED_FROM, 'OrdinalIgnoreCase') }; @($found).Count";
    let output = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env("STARTED_BY", parent.to_string())
        .env("STARTED_FROM", built("cad-mcp").with_file_name("simulator"))
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8(output.stdout).unwrap().trim().parse().unwrap()
}

/// `since` is when the process that started them has ended.
#[track_caller]
pub fn assert_simulators_go(parent: u32, since: Instant, within: Duration) {
    // Looking takes about a second, so what counts is the time when it began.
    loop {
        let begun = since.elapsed();
        if simulators_of(parent) == 0 {
            return;
        }
        assert!(begun < within, "the simulator still runs");
    }
}
