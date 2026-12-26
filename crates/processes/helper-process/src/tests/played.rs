//! Helpers that do what a test wants. They are this program again, in a process of its own.

#![allow(unsafe_code)]

use std::{
    env,
    fs::{self, OpenOptions},
    os::windows::{fs::OpenOptionsExt, process::CommandExt},
    path::Path,
    process::{Command, Stdio, exit},
    thread,
    time::{Duration, Instant},
};

use windows_sys::Win32::System::{Console::GetConsoleWindow, Threading::CREATE_NO_WINDOW};

use crate::{Limits, Process};

const PART: &str = "ALLSMITH_TEST_PART";

/// Written by whoever hangs, and open as long as they do.
pub const HELD: &str = "held.txt";
pub const REPORT: &str = "report.txt";

/// Works in this folder and has only the variables that a program needs, and one that says what to play.
pub fn played(folder: &Path, part: &str) -> Command {
    let (_, module) = module_path!().split_once("::").unwrap();
    let mut command = Command::new(env::current_exe().unwrap());
    command.args(["--exact", &format!("{module}::plays_its_part")]).current_dir(folder);
    command.env_clear().env("SystemRoot", env::var_os("SystemRoot").unwrap()).env(PART, part);
    command.stdout(Stdio::null()).stderr(Stdio::null());
    command
}

/// The command line of Windows, which runs these words in this folder.
pub fn shell(folder: &Path, words: &str) -> Command {
    let mut command = Command::new(Path::new(&env::var_os("SystemRoot").unwrap()).join(r"System32\cmd.exe"));
    command.current_dir(folder).args(["/d", "/c", words]);
    command
}

/// Two programs, of which the second runs for a minute with an open file.
pub fn hanging(folder: &Path) -> Command {
    shell(folder, &format!(r"%SystemRoot%\System32\ping.exe -n 60 127.0.0.1 >{HELD}"))
}

/// Whether the program that hangs in this folder is there. Windows would not open its file for anybody else.
pub fn is_hanging(folder: &Path) -> bool {
    let file = folder.join(HELD);
    file.exists() && OpenOptions::new().write(true).share_mode(0).open(file).is_err()
}

pub fn wait_for(what: &str, longest: Duration, is_there: impl Fn() -> bool) {
    let start = Instant::now();
    while !is_there() {
        assert!(start.elapsed() < longest, "waited in vain for {what}");
        thread::sleep(Duration::from_millis(10));
    }
}

/// No test by itself, `played` runs it.
#[test]
fn plays_its_part() {
    let Ok(part) = env::var(PART) else { return };
    let folder = env::current_dir().unwrap();
    let start_hanging = || {
        let process = Process::start(&mut hanging(&folder), Limits::default()).unwrap();
        wait_for("the helper", Duration::from_secs(20), || is_hanging(&folder));
        process
    };
    let sleep = || thread::sleep(Duration::from_secs(60));
    match &*part {
        "ends with a helper" => {
            let _helper = start_hanging();
            exit(0);
        }
        "is killed with a helper" => {
            let _helper = start_hanging();
            sleep();
        }
        "drops a helper" => {
            drop(start_hanging());
            sleep();
        }
        "starts another" => {
            let _ = shell(&folder, &format!("echo there>{REPORT}")).creation_flags(CREATE_NO_WINDOW).status();
        }
        "takes memory" => {
            let mut taken = Vec::new();
            loop {
                taken.push(vec![1u8; 1 << 20]);
                thread::sleep(Duration::from_millis(1));
            }
        }
        "reports" => {
            let mut names: Vec<String> = env::vars().map(|(name, _)| name).collect();
            names.sort();
            // SAFETY: takes nothing and only looks.
            let has_window = !unsafe { GetConsoleWindow() }.is_null();
            fs::write(REPORT, format!("{names:?} {has_window}")).unwrap();
        }
        other => panic!("{other}"),
    }
}
