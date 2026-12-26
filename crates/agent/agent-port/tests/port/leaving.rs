use std::{
    os::windows::process::CommandExt,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use serde_json::json;

use crate::{
    http::{Connection, Request},
    server::{PATIENCE, Rig},
};

const AT_ONCE: Duration = Duration::from_secs(2);
const NO_WINDOW: u32 = 0x0800_0000;

/// Returns while the call runs.
fn with_a_call(rig: &Rig) -> Connection {
    let mut connection = Connection::to(rig);
    connection.write(&Request::call(rig, "wait", json!({ "ms": PATIENCE.as_millis() as u64 })).text());
    rig.hear("began");
    connection
}

#[test]
fn t_port_06_a_client_that_hangs_up_cancels_its_call() {
    let rig = Rig::new();
    let (leaving, mut staying) = (with_a_call(&rig), Connection::to(&rig));
    drop(leaving);
    rig.hear("over");
    staying.write(&Request::call(&rig, "echo", json!({})).text());
    assert_eq!(staying.answer().status, 200);
}

#[test]
fn t_port_06_closing_the_port_cancels_what_runs_and_waits_for_nothing() {
    let mut rig = Rig::new();
    let (mut busy, mut idle) = (with_a_call(&rig), Connection::to(&rig));
    let begun = Instant::now();
    rig.close();
    rig.hear("over");
    assert!(busy.is_closed() && idle.is_closed());
    assert!(begun.elapsed() < AT_ONCE, "{:?}", begun.elapsed());
}

/// Windows can hand open connections on to programs that are started, and they would stay open with those.
#[test]
fn t_port_06_a_program_started_meanwhile_does_not_keep_a_connection_open() {
    let mut rig = Rig::new();
    let mut client = Connection::to(&rig);
    client.write(&Request::call(&rig, "echo", json!({})).text());
    assert_eq!(client.answer().status, 200);
    let mut started = Command::new("ping")
        .args(["-n", "30", "127.0.0.1"])
        .creation_flags(NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let begun = Instant::now();
    rig.close();
    let is_closed = client.is_closed();
    let took = begun.elapsed();
    let runs_still = started.try_wait().unwrap().is_none();
    started.kill().unwrap();
    started.wait().unwrap();
    assert!(runs_still, "the other program ended too early to show anything");
    assert!(is_closed && took < AT_ONCE, "{took:?}");
}
