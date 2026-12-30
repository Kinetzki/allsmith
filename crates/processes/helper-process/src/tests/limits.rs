//! What a helper may not do, and when it is over.

use std::{
    fs,
    os::windows::process::CommandExt,
    thread,
    time::{Duration, Instant},
};

use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

use crate::{
    Ending, Limits, Process, Stop,
    tests::played::{HELD, REPORT, hanging, is_hanging, played, shell, wait_for},
};

const LONG: Duration = Duration::from_secs(30);
const SOON: Duration = Duration::from_secs(1);

/// The starter is no helper itself, because everything that it starts would end with it then.
#[test]
fn t_helper_02_a_helper_ends_with_the_program_that_started_it() {
    for part in ["ends with a helper", "is killed with a helper", "drops a helper"] {
        let place = tempfile::tempdir().unwrap();
        let mut starter = played(place.path(), part).creation_flags(CREATE_NO_WINDOW).spawn().unwrap();
        let is_gone = || !is_hanging(place.path());
        wait_for("the helper", LONG, || place.path().join(HELD).exists());
        match part {
            "ends with a helper" => {
                starter.wait().unwrap();
                wait_for("the end of the helper", SOON, is_gone);
            }
            "is killed with a helper" => {
                wait_for("the helper", LONG, || is_hanging(place.path()));
                starter.kill().unwrap();
                wait_for("the end of the helper", SOON, is_gone);
            }
            _ => {
                wait_for("the end of the helper", LONG, is_gone);
                assert!(starter.try_wait().unwrap().is_none(), "the starter is still there");
                starter.kill().unwrap();
            }
        }
        starter.wait().unwrap();
    }
}

#[test]
fn t_helper_03_a_helper_that_has_to_be_alone_starts_no_other_program() {
    for alone in [true, false] {
        let place = tempfile::tempdir().unwrap();
        let folder = place.path();
        let words = format!(r"%SystemRoot%\System32\cmd.exe /d /c echo there>{REPORT}.txt& exit 0");
        for (mut command, file) in
            [(played(folder, "starts another"), REPORT), (shell(folder, &words), "report.txt.txt")]
        {
            let mut process = Process::start(&mut command, Limits { alone, ..Default::default() }).unwrap();
            assert!(matches!(process.wait(LONG, &Stop::default()).unwrap(), Ending::Exited(_)));
            let left = fs::read_to_string(folder.join(file)).unwrap_or_default();
            assert_eq!(left.trim(), if alone { "" } else { "there" }, "{file}");
        }
    }
}

#[test]
fn t_helper_04_a_helper_is_ended_and_the_caller_learns_why() {
    let place = tempfile::tempdir().unwrap();
    let folder = place.path();
    let ended = |process: Process| {
        let start = Instant::now();
        drop(process);
        // Dropping it waits only for its first program. The others can end a moment later.
        wait_for("the end of the helper", SOON, || !is_hanging(folder));
        assert!(start.elapsed() < SOON);
    };

    let mut process = Process::start(&mut hanging(folder), Limits::default()).unwrap();
    wait_for("the helper", LONG, || is_hanging(folder));
    assert!(matches!(process.wait(Duration::from_millis(100), &Stop::default()).unwrap(), Ending::TooLate));
    assert!(is_hanging(folder), "it goes on until it is dropped");
    ended(process);

    let mut process = Process::start(&mut hanging(folder), Limits::default()).unwrap();
    let stop = Stop::default();
    thread::scope(|scope| {
        scope.spawn(|| {
            thread::sleep(Duration::from_millis(100));
            stop.set();
        });
        assert!(matches!(process.wait(LONG, &stop).unwrap(), Ending::Stopped));
    });
    ended(process);

    let limits = Limits { memory: Some(64 << 20), ..Default::default() };
    let mut process = Process::start(&mut played(folder, "takes memory"), limits).unwrap();
    assert!(matches!(process.wait(LONG, &Stop::default()).unwrap(), Ending::OutOfMemory));
    ended(process);
}
