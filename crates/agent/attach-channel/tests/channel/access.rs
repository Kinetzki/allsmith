//! Who can reach the pipe, and when it exists.

use std::{
    fs::OpenOptions,
    io::{Read, Write},
    path::Path,
    sync::atomic::Ordering,
    thread,
    time::{Duration, Instant},
};

use crate::support::{FakeTools, pipe_name};
use allsmith_agent_tools::ToolDispatcher;
use allsmith_attach_channel::{AttachClient, AttachError, AttachServer};
use serde_json::json;

fn is_listening(folder: &Path) -> bool {
    !matches!(AttachClient::connect(folder), Err(AttachError::NotListening))
}

fn code(client: &AttachClient) -> String {
    code_of(client, "echo")
}

fn code_of(client: &AttachClient, tool: &str) -> String {
    client.dispatch(tool, json!({})).unwrap_err().code
}

#[test]
fn t_attach_01_no_pipe_exists_while_access_is_off() {
    let folder = tempfile::tempdir().unwrap();
    assert!(!is_listening(folder.path()));
    let server = AttachServer::start(folder.path(), FakeTools::new()).unwrap();
    assert!(is_listening(folder.path()));
    drop(server);
    assert!(!is_listening(folder.path()));
    let error = OpenOptions::new().read(true).write(true).open(pipe_name(folder.path())).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
}

#[test]
fn another_project_is_not_offered() {
    let (open, other) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let _server = AttachServer::start(open.path(), FakeTools::new()).unwrap();
    assert!(!is_listening(other.path()));
}

#[test]
fn a_name_that_is_already_taken_is_an_error() {
    let folder = tempfile::tempdir().unwrap();
    let _first = AttachServer::start(folder.path(), FakeTools::new()).unwrap();
    assert!(matches!(AttachServer::start(folder.path(), FakeTools::new()), Err(AttachError::Io(_))));
}

#[test]
fn t_attach_03_a_bad_message_closes_only_that_connection() {
    let folder = tempfile::tempdir().unwrap();
    let tools = FakeTools::new();
    let _server = AttachServer::start(folder.path(), tools.clone()).unwrap();
    let healthy = AttachClient::connect(folder.path()).unwrap();

    let hello = b"\x1c\0\0\0{\"type\":\"hello\",\"version\":2}".as_slice();
    let too_large = [hello, &(32u32 * 1024 * 1024 + 1).to_le_bytes(), b"{"].concat();
    let cases: [(&str, &[u8]); 6] = [
        ("over 32 MB", &too_large),
        ("garbage instead of a greeting", b"GET / HTTP/1.1\r\n\r\n"),
        ("garbage after the greeting", &[hello, b"\x02\0\0\0!!"].concat()),
        ("unknown message", &[hello, b"\x0f\0\0\0{\"type\":\"stop\"}"].concat()),
        ("call before the greeting", b"\x2c\0\0\0{\"type\":\"call\",\"tool\":\"echo\",\"arguments\":{}}"),
        ("second greeting", &[hello, hello].concat()),
    ];
    for (name, bytes) in cases {
        let mut pipe = OpenOptions::new().read(true).write(true).open(pipe_name(folder.path())).unwrap();
        // The server may hang up before everything is written, which is what the test wants.
        let _ = pipe.write_all(bytes);
        let started = Instant::now();
        let mut rest = Vec::new();
        let _ = pipe.read_to_end(&mut rest);
        assert!(started.elapsed() < Duration::from_secs(3), "{name}: the connection stayed open");
    }
    assert_eq!(tools.calls.load(Ordering::SeqCst), 0);
    healthy.dispatch("echo", json!({})).unwrap();
}

#[test]
fn an_older_or_newer_client_is_told_so() {
    let folder = tempfile::tempdir().unwrap();
    let _server = AttachServer::start(folder.path(), FakeTools::new()).unwrap();
    let mut pipe = OpenOptions::new().read(true).write(true).open(pipe_name(folder.path())).unwrap();
    pipe.write_all(b"\x1c\0\0\0{\"type\":\"hello\",\"version\":9}").unwrap();
    let mut reply = Vec::new();
    pipe.read_to_end(&mut reply).unwrap();
    assert_eq!(&reply[4..], br#"{"type":"wrong_version","supported":2}"#);
}

#[test]
fn t_attach_04_switching_access_off_closes_connections_for_good() {
    let folder = tempfile::tempdir().unwrap();
    let server = AttachServer::start(folder.path(), FakeTools::new()).unwrap();
    let client = AttachClient::connect(folder.path()).unwrap();
    client.dispatch("echo", json!({})).unwrap();
    drop(server);
    assert_eq!(code(&client), "APP_DISCONNECTED");

    let _again = AttachServer::start(folder.path(), FakeTools::new()).unwrap();
    assert_eq!(code(&client), "APP_DISCONNECTED");
}

#[test]
fn t_attach_04_switching_access_off_cancels_a_running_script() {
    let folder = tempfile::tempdir().unwrap();
    let tools = FakeTools::new();
    let server = AttachServer::start(folder.path(), tools.clone()).unwrap();
    let client = AttachClient::connect(folder.path()).unwrap();
    let call = thread::spawn(move || code_of(&client, "script"));
    tools.wait_until_blocked();
    drop(server);
    tools.wait_until_cancelled();
    assert_eq!(call.join().unwrap(), "APP_DISCONNECTED");
}

#[test]
fn t_attach_04_a_running_call_does_not_hold_the_connection_open() {
    let folder = tempfile::tempdir().unwrap();
    let tools = FakeTools::new();
    let server = AttachServer::start(folder.path(), tools.clone()).unwrap();
    let client = AttachClient::connect(folder.path()).unwrap();
    let call = thread::spawn(move || code_of(&client, "wait"));
    tools.wait_until_blocked();

    let started = Instant::now();
    drop(server);
    assert_eq!(call.join().unwrap(), "APP_DISCONNECTED");
    assert!(started.elapsed() < Duration::from_secs(1), "{:?}", started.elapsed());
    assert!(!is_listening(folder.path()));
    let _again = AttachServer::start(folder.path(), FakeTools::new()).unwrap();
    tools.release();
}
