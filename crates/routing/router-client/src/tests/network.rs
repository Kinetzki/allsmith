//! T-ROUTER-04: nothing leaves the computer, and nothing is written outside the router's folder.

use std::{
    collections::BTreeMap,
    env, fs,
    io::Read,
    net::TcpListener,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, SystemTime},
};

use allsmith_helper_process::{Ending, Folder};
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

use crate::{
    Router, Stop, Task,
    program::HELPER,
    tests::support::{LIMITS, real_router},
};

/// Two pads with a wall between them, which only the other layer leads around.
const BOARD: &str = include_str!("small.dsn");

/// 98 connections that all want to go through the middle, enough for several seconds.
fn busy_board() -> String {
    const SIDE: i32 = 14;
    let last = SIDE * SIDE - 1;
    let place = |index: i32| 2500 * index - 1250 * (SIDE - 1);
    let all = |write: &dyn Fn(i32) -> String, count: i32| (0..count).map(write).collect::<Vec<_>>().join("\n");
    let mut board = BOARD.replace("10000", "20000");
    for (old, new) in [
        ("(keepout K1 (polygon L1 0 -200 -6000 200 -6000 200 6000 -200 6000) (clearance_class S2))", String::new()),
        (
            "(pin P1 (clearance_class S2))\n(pin P2 (clearance_class S2))",
            all(&|pin| format!("(pin P{pin} (clearance_class S2))"), last + 1),
        ),
        (
            "(pin T1 P1 -5000 0)\n(pin T1 P2 5000 0)",
            all(&|pin| format!("(pin T1 P{pin} {} {})", place(pin % SIDE), place(pin / SIDE)), last + 1),
        ),
        (
            "(net N1 (pins C1-P1 C1-P2))",
            all(&|net| format!("(net N{net} (pins C1-P{net} C1-P{}))", last - net), SIDE * SIDE / 2),
        ),
        ("(class W1 N1", format!("(class W1 {}", all(&|net| format!("N{net}"), SIDE * SIDE / 2))),
    ] {
        assert!(board.contains(old), "{old}");
        board = board.replace(old, &new);
    }
    board
}

/// Both ends of every connection that a process has now.
fn connections_of(process: u32) -> Vec<(String, String)> {
    let netstat = Path::new(&env::var_os("SystemRoot").unwrap()).join("System32/netstat.exe");
    let output = Command::new(netstat).arg("-ano").creation_flags(CREATE_NO_WINDOW).output().unwrap();
    let all = String::from_utf8_lossy(&output.stdout).into_owned();
    let all = all.lines().map(|line| line.split_ascii_whitespace().collect::<Vec<_>>());
    let own = all.filter(|words| words.last().is_some_and(|word| *word == process.to_string()));
    own.map(|words| (words[1].to_owned(), words[2].to_owned())).collect()
}

/// Instead of the closed port, somebody notes here what arrives.
#[test]
#[ignore = "slow"]
fn t_router_04_all_that_the_router_wants_from_the_network_goes_to_the_closed_port() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let place = tempfile::tempdir().unwrap();
    let mut router = real_router(place.path());
    router.proxy_port = listener.local_addr().unwrap().port();

    let board = busy_board();
    let task = Task { board: board.as_bytes(), limits: LIMITS };
    let folder = Folder::new(place.path(), HELPER).unwrap();
    let mut process = router.start(&folder, &task, None, Duration::from_secs(4)).unwrap();
    let mut wishes = Vec::new();
    loop {
        let now = process.wait(Duration::ZERO, &Stop::default()).unwrap();
        while let Ok((mut caller, _)) = listener.accept() {
            caller.set_nonblocking(false).unwrap();
            caller.set_read_timeout(Some(Duration::from_secs(1))).unwrap();
            let mut words = [0; 200];
            let count = caller.read(&mut words).unwrap_or(0);
            wishes.push(String::from_utf8_lossy(&words[..count]).into_owned());
        }
        if let Ending::Exited(status) = now {
            assert!(status.success());
            break;
        }
        for (here, there) in connections_of(process.child().id()) {
            assert!(here.starts_with("127.0.0.1:"), "reachable from outside: {here}");
            assert!(there.starts_with("127.0.0.1:") || there == "0.0.0.0:0", "connected to {there}");
        }
    }
    assert_ne!(fs::metadata(folder.file("result.ses")).unwrap().len(), 0);
    // If this fails for want of wishes, the router no longer looks for updates or no longer heeds the proxy.
    assert!(!wishes.is_empty());
    for wish in wishes {
        assert!(wish.starts_with("CONNECT api.github.com:443 "), "{wish}");
    }
}

/// Where the router keeps things when nobody tells it another place.
fn usual_places() -> Vec<PathBuf> {
    let folders = ["APPDATA", "LOCALAPPDATA", "PROGRAMDATA", "USERPROFILE", "TEMP"].into_iter().filter_map(env::var_os);
    folders.map(PathBuf::from).chain([env::current_dir().unwrap()]).collect()
}

/// Everything of Freerouting and of Java's own records in these folders.
fn traces(folders: &[PathBuf]) -> BTreeMap<PathBuf, (u64, Option<SystemTime>)> {
    let mut own = Vec::new();
    for entry in folders.iter().filter_map(|folder| fs::read_dir(folder).ok()).flatten().flatten() {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if ["freerouting", "hsperfdata", "hs_err"].iter().any(|known| name.contains(known)) {
            own.push(entry.path());
        }
    }
    everything_in(own)
}

/// With its size and when it changed.
fn everything_in(mut open: Vec<PathBuf>) -> BTreeMap<PathBuf, (u64, Option<SystemTime>)> {
    let mut found = BTreeMap::new();
    while let Some(path) = open.pop() {
        let Ok(about) = fs::symlink_metadata(&path) else { continue };
        if about.is_dir() {
            open.extend(fs::read_dir(&path).into_iter().flatten().flatten().map(|entry| entry.path()));
        }
        found.insert(path, (about.len(), about.modified().ok()));
    }
    found
}

#[test]
#[ignore = "slow"]
fn t_router_04_nothing_is_written_outside_the_folder_of_the_round() {
    let place = tempfile::tempdir().unwrap();
    let router = real_router(place.path());
    let beside = env::current_exe().unwrap().with_file_name("router");
    let found = || (traces(&usual_places()), everything_in(vec![beside.clone()]));
    let before = found();
    let round =
        router.round(&Task { board: BOARD.as_bytes(), limits: LIMITS }, None, Duration::from_secs(5), &Stop::default());
    assert_eq!(round.unwrap().open, 0);
    assert_eq!(found(), before);
    assert_eq!(fs::read_dir(place.path()).unwrap().count(), 0);
}
