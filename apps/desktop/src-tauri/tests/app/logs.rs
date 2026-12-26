//! The app's log: its files, and what agents see of it.

use std::{fs, io::Write};

use allsmith_agent_tools::Run;
use allsmith_desktop_lib::app_log::AppLog;
use tempfile::TempDir;

fn write(log: &AppLog, text: &str) {
    (&*log.writer()).write_all(text.as_bytes()).unwrap();
}

fn lies_there(folder: &TempDir) -> Vec<String> {
    let files = fs::read_dir(folder.path()).unwrap();
    let mut names: Vec<_> = files.map(|file| file.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    names
}

/// What a run that ended has written.
fn run(folder: &TempDir, text: &str) {
    drop(AppLog::open(folder.path()).unwrap());
    fs::write(folder.path().join("allsmith.log"), text).unwrap();
}

#[test]
fn t_shell_23_the_log_of_the_run_before_is_kept_and_older_ones_are_gone() {
    let folder = TempDir::new().unwrap();
    let first = AppLog::open(&folder.path().join("new")).unwrap();
    assert_eq!(
        (first.end_of(Run::Current).unwrap(), first.end_of(Run::Previous).unwrap()),
        (Some(String::new()), None)
    );
    for text in ["one", "two", "three"] {
        run(&folder, text);
    }
    let log = AppLog::open(folder.path()).unwrap();
    assert_eq!(log.end_of(Run::Previous).unwrap().unwrap(), "three");
    assert_eq!(log.end_of(Run::Current).unwrap().unwrap(), "");
    assert_eq!(lies_there(&folder), ["allsmith-previous.log", "allsmith.log", "new"]);
}

#[test]
fn t_shell_23_a_log_that_cannot_be_moved_does_not_stop_the_next_one() {
    let folder = TempDir::new().unwrap();
    run(&folder, "one");
    fs::create_dir_all(folder.path().join("allsmith-previous.log").join("in the way")).unwrap();
    let log = AppLog::open(folder.path()).unwrap();
    assert_eq!(log.end_of(Run::Current).unwrap().unwrap(), "");
    assert!(log.end_of(Run::Previous).is_err());
}

#[test]
fn t_shell_23_a_second_window_leaves_the_first_one_its_own_log() {
    let folder = TempDir::new().unwrap();
    let first = AppLog::open(folder.path()).unwrap();
    write(&first, "of the first\n");
    let second = AppLog::open(folder.path()).unwrap();
    write(&second, "of the second\n");
    write(&first, "of the first again\n");
    assert_eq!(first.end_of(Run::Current).unwrap().unwrap(), "of the first\nof the first again\n");
    assert_eq!(second.end_of(Run::Current).unwrap().unwrap(), "of the second\n");
}

#[test]
fn t_shell_23_only_the_end_of_a_long_log_is_read() {
    let folder = TempDir::new().unwrap();
    let log = AppLog::open(folder.path()).unwrap();
    write(&log, &"x".repeat(2 << 20));
    write(&log, "the end");
    let shown = log.end_of(Run::Current).unwrap().unwrap();
    assert!(shown.len() == 1 << 20 && shown.ends_with("xthe end"), "{}", shown.len());
}
