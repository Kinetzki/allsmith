//! T-ROUTER-02: the router goes when it is no longer wanted.

use std::{
    env,
    fs::OpenOptions,
    os::windows::{fs::OpenOptionsExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

use crate::{
    Router, RouterError, RouterProgram, Stop,
    installation::Installation,
    tests::support::{Bench, HANGS, TASK, real_router, waited_for},
};

const LONG: Duration = Duration::from_secs(60);
const SOON: Duration = Duration::from_secs(2);

const PROGRAM: &str = "ALLSMITH_TEST_ROUTER";
const PLACE: &str = "ALLSMITH_TEST_PLACE";

/// Whether nobody has this file open any more.
fn is_free(file: &Path) -> bool {
    OpenOptions::new().write(true).share_mode(0).open(file).is_ok()
}

#[test]
fn t_router_02_a_stop_ends_the_round_at_once() {
    let bench = Bench::new(&[HANGS]);
    let (router, stop) = (bench.router(), Stop::default());
    thread::scope(|scope| {
        let round = scope.spawn(|| router.round(&TASK, None, LONG, &stop));
        bench.folder_of_hanging();
        let start = Instant::now();
        stop.set();
        assert_eq!(round.join().unwrap(), Err(RouterError::Stopped));
        assert!(start.elapsed() < SOON);
        // Windows would not remove it while a program has a file there open.
        assert_eq!(bench.folders(), Vec::<PathBuf>::new());
    });
    assert_eq!(router.round(&TASK, None, LONG, &stop), Err(RouterError::Stopped), "it is still set");
}

#[test]
fn t_router_02_the_real_router_ends_at_once_too() {
    let place = tempfile::tempdir().unwrap();
    let (router, stop) = (real_router(place.path()), Stop::default());
    let count = || place.path().read_dir().unwrap().count();
    thread::scope(|scope| {
        let round = scope.spawn(|| router.round(&TASK, None, LONG, &stop));
        waited_for("the router to start", || {
            let mut folders = place.path().read_dir().unwrap();
            folders.any(|folder| folder.unwrap().path().join("settings").exists()).then_some(())
        });
        let start = Instant::now();
        stop.set();
        // It may have seen by itself that this is no board.
        assert!(matches!(round.join().unwrap(), Err(RouterError::Stopped | RouterError::Failed { .. })));
        assert!(start.elapsed() < SOON);
        assert_eq!(count(), 0);
    });
}

#[test]
fn t_router_02_a_round_that_waits_for_another_one_can_be_stopped() {
    let bench = Bench::new(&[HANGS]);
    let (router, stops) = (bench.router(), [Stop::default(), Stop::default()]);
    thread::scope(|scope| {
        let first = scope.spawn(|| router.round(&TASK, None, LONG, &stops[0]));
        bench.folder_of_hanging();
        let second = scope.spawn(|| router.round(&TASK, None, LONG, &stops[1]));
        thread::sleep(Duration::from_millis(300));
        assert_eq!(bench.folders().len(), 1, "one at a time");
        stops[1].set();
        assert_eq!(second.join().unwrap(), Err(RouterError::Stopped));
        assert!(!first.is_finished());
        stops[0].set();
        assert_eq!(first.join().unwrap(), Err(RouterError::Stopped));
    });
}

/// No test by itself: the next one runs it in a program of its own.
#[test]
fn starts_a_round_and_waits() {
    if let (Some(program), Some(place)) = (env::var_os(PROGRAM), env::var_os(PLACE)) {
        let installed = Installation { program: program.into(), arguments: Vec::new() };
        let _ = RouterProgram::working_in(installed, place.into()).round(&TASK, None, LONG, &Stop::default());
    }
}

#[test]
fn t_router_02_the_router_ends_with_the_program_that_started_it() {
    let bench = Bench::new(&[HANGS]);
    let (_, module) = module_path!().split_once("::").unwrap();
    let mut starter = Command::new(env::current_exe().unwrap())
        .args(["--exact", &format!("{module}::starts_a_round_and_waits")])
        .env(PROGRAM, &bench.program)
        .env(PLACE, bench.place.path())
        .stdout(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .unwrap();
    let folder = bench.folder_of_hanging();
    bench.router();
    assert!(folder.exists(), "another allsmith leaves it alone");
    assert!(!is_free(&folder.join("held.txt")));

    starter.kill().unwrap();
    starter.wait().unwrap();
    let start = Instant::now();
    waited_for("the router to end", || is_free(&folder.join("held.txt")).then_some(()));
    assert!(start.elapsed() < SOON);
    assert!(folder.exists(), "nobody was left to remove it");
    bench.router();
    assert_eq!(bench.folders(), Vec::<PathBuf>::new());
}
