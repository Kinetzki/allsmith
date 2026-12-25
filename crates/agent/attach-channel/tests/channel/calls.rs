//! Tool calls that cross the pipe.

use std::{
    fs::OpenOptions,
    io::{Read, Write},
    sync::Arc,
    thread,
};

use crate::support::{FakeTools, frame, pipe_name};
use allsmith_agent_tools::{CancelFlag, ToolDispatcher, ToolError, ToolOutput};
use allsmith_attach_channel::{AttachClient, AttachServer};
use serde_json::{Value, json};

fn json_reply(value: Value) -> Result<ToolOutput, ToolError> {
    Ok(ToolOutput::Json { value })
}

#[test]
fn t_seam_18_a_call_is_dispatched_and_answered() {
    let folder = tempfile::tempdir().unwrap();
    let _server = AttachServer::start(folder.path(), FakeTools::new()).unwrap();
    let client = AttachClient::connect(folder.path()).unwrap();

    assert_eq!(client.dispatch("echo", json!({ "name": "Ü" })), json_reply(json!({ "name": "Ü" })));
    let refused = ToolError {
        code: "BUILD_FAILED".to_owned(),
        message: "the fillet is too large".to_owned(),
        details: json!({ "radius": 5 }),
    };
    assert_eq!(client.dispatch("refuse", json!({})), Err(refused));
}

#[test]
fn a_panicking_tool_is_an_error_and_the_connection_lives_on() {
    let folder = tempfile::tempdir().unwrap();
    let _server = AttachServer::start(folder.path(), FakeTools::new()).unwrap();
    let client = AttachClient::connect(folder.path()).unwrap();
    assert_eq!(client.dispatch("panic", json!({})).unwrap_err().code, "INTERNAL");
    assert_eq!(client.dispatch("echo", json!(1)), json_reply(json!(1)));
}

#[test]
fn several_clients_work_at_once() {
    let folder = tempfile::tempdir().unwrap();
    let tools = FakeTools::new();
    let _server = AttachServer::start(folder.path(), tools.clone()).unwrap();
    let blocked = Arc::new(AttachClient::connect(folder.path()).unwrap());
    let waiting = thread::spawn({
        let blocked = blocked.clone();
        move || blocked.dispatch("wait", json!({}))
    });
    tools.wait_until_blocked();

    let others: Vec<_> = (0..5).map(|_| AttachClient::connect(folder.path()).unwrap()).collect();
    for (index, client) in others.iter().enumerate() {
        assert_eq!(client.dispatch("echo", json!(index)), json_reply(json!(index)));
    }
    tools.release();
    assert_eq!(waiting.join().unwrap(), json_reply(Value::Null));
}

#[test]
fn t_script_09_a_cancel_reaches_the_running_script_and_the_connection_lives_on() {
    let folder = tempfile::tempdir().unwrap();
    let tools = FakeTools::new();
    let _server = AttachServer::start(folder.path(), tools.clone()).unwrap();
    let client = AttachClient::connect(folder.path()).unwrap();
    let cancel = CancelFlag::default();
    let ended = thread::scope(|scope| {
        let call = scope.spawn(|| client.dispatch_cancellable("script", json!({}), &cancel));
        tools.wait_until_blocked();
        cancel.cancel();
        call.join().unwrap()
    });
    assert_eq!(ended.unwrap_err().code, "CANCELLED");
    assert_eq!(client.dispatch("is_cancelled", json!({})), json_reply(json!(false)));
}

#[test]
fn t_script_09_a_client_that_leaves_cancels_its_script() {
    let folder = tempfile::tempdir().unwrap();
    let tools = FakeTools::new();
    let _server = AttachServer::start(folder.path(), tools.clone()).unwrap();
    let mut pipe = OpenOptions::new().read(true).write(true).open(pipe_name(folder.path())).unwrap();
    pipe.write_all(&frame(&json!({ "type": "hello", "version": 2 }))).unwrap();
    pipe.write_all(&frame(&json!({ "type": "call", "tool": "script", "arguments": {} }))).unwrap();
    tools.wait_until_blocked();
    drop(pipe);
    tools.wait_until_cancelled();
}

#[test]
fn a_cancel_that_comes_too_late_does_not_hit_the_next_call() {
    let folder = tempfile::tempdir().unwrap();
    let _server = AttachServer::start(folder.path(), FakeTools::new()).unwrap();
    let mut pipe = OpenOptions::new().read(true).write(true).open(pipe_name(folder.path())).unwrap();
    let mut exchange = |sent: &[Value]| {
        sent.iter().for_each(|message| pipe.write_all(&frame(message)).unwrap());
        let mut length = [0; 4];
        pipe.read_exact(&mut length).unwrap();
        let mut reply = vec![0; u32::from_le_bytes(length) as usize];
        pipe.read_exact(&mut reply).unwrap();
        serde_json::from_slice::<Value>(&reply).unwrap()
    };
    assert_eq!(exchange(&[json!({ "type": "hello", "version": 2 })]), json!({ "type": "welcome" }));
    let ask = json!({ "type": "call", "tool": "is_cancelled", "arguments": {} });
    let not_cancelled = json!({ "type": "reply", "result": { "Ok": { "type": "json", "value": false } } });
    assert_eq!(exchange(&[json!({ "type": "cancel" }), ask.clone()]), not_cancelled);
    assert_eq!(exchange(&[json!({ "type": "cancel" }), ask]), not_cancelled);
}

#[test]
#[ignore = "slow"]
fn messages_up_to_32_mb_pass_and_larger_ones_are_refused_without_losing_the_connection() {
    let folder = tempfile::tempdir().unwrap();
    let _server = AttachServer::start(folder.path(), FakeTools::new()).unwrap();
    let client = AttachClient::connect(folder.path()).unwrap();

    let ToolOutput::Json { value } = client.dispatch("big", json!({ "bytes": 30_000_000 })).unwrap() else {
        panic!("expected JSON");
    };
    assert_eq!(value.as_str().unwrap().len(), 30_000_000);
    assert_eq!(client.dispatch("big", json!({ "bytes": 34_000_000 })).unwrap_err().code, "REPLY_TOO_LARGE");
    assert_eq!(client.dispatch("echo", json!("x".repeat(34_000_000))).unwrap_err().code, "INVALID_ARGS");
    assert_eq!(client.dispatch("echo", json!(1)), json_reply(json!(1)));
}
