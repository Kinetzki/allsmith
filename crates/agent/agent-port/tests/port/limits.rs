use std::{
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use allsmith_agent_port::Limits;
use serde_json::json;

use crate::{
    http::{Connection, Request},
    server::{PATIENCE, Rig},
};

const SILENCE: Duration = Duration::from_millis(400);

#[test]
fn t_port_08_one_connection_too_many_waits_for_its_turn() {
    let rig = Rig::within(Limits { connections: 2, ..Limits::default() });
    let ask = |connection: &mut Connection| {
        connection.write(&Request::call(&rig, "echo", json!({})).text());
        assert_eq!(connection.answer().status, 200);
    };
    let (mut first, mut second) = (Connection::to(&rig), Connection::to(&rig));
    ask(&mut first);
    ask(&mut second);
    let mut third = Connection::to(&rig);
    third.write(&Request::call(&rig, "echo", json!({})).text());
    thread::scope(|scope| {
        let (tell, told) = mpsc::channel();
        scope.spawn(move || tell.send(third.answer().status).unwrap());
        assert!(told.recv_timeout(Duration::from_millis(300)).is_err(), "there was no room yet");
        drop(first);
        assert_eq!(told.recv_timeout(PATIENCE), Ok(200));
    });
    ask(&mut second);
}

#[test]
fn t_port_08_a_silent_client_is_closed_after_its_time() {
    let rig = Rig::within(Limits { silence: SILENCE, ..Limits::default() });
    let begun = Instant::now();
    let mut nothing = Connection::to(&rig);
    let mut half_a_head = Connection::to(&rig);
    half_a_head.write("POST /mcp HTTP/1.1\r\n");
    let mut between_requests = Connection::to(&rig);
    between_requests.write(&Request::call(&rig, "echo", json!({})).text());
    assert_eq!(between_requests.answer().status, 200);
    let mut half_a_body = Connection::to(&rig);
    half_a_body.write(&(Request::call(&rig, "echo", json!({})).with("Content-Length", "100").head() + "{"));

    assert_eq!(half_a_body.answer().status, 408);
    for connection in [&mut nothing, &mut half_a_head, &mut between_requests, &mut half_a_body] {
        assert!(connection.is_closed());
    }
    let took = begun.elapsed();
    assert!((SILENCE..PATIENCE / 2).contains(&took), "{took:?}");
}

#[test]
fn t_port_08_a_long_call_is_not_silence() {
    let rig = Rig::within(Limits { silence: SILENCE, ..Limits::default() });
    let time = SILENCE.as_millis() as u64 * 3;
    assert_eq!(Request::call(&rig, "wait", json!({ "ms": time })).send(&rig).echo()["arguments"]["ms"], time);
}
