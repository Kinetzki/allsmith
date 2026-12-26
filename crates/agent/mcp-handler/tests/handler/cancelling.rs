use std::{
    sync::{
        Mutex,
        mpsc::{self, Receiver},
    },
    time::Duration,
};

use serde_json::json;

use crate::support::{Client, PlayedTools};

const PATIENCE: Duration = Duration::from_secs(10);

/// Returns while the script runs.
fn with_a_script() -> (Client, Receiver<&'static str>) {
    let (tell, told) = mpsc::channel();
    let mut client = Client::of(PlayedTools { scripts: Mutex::new(tell) });
    let call = json!({ "name": "run_script", "arguments": {} });
    client.send(&json!({ "jsonrpc": "2.0", "id": "script", "method": "tools/call", "params": call }));
    while told.try_recv() != Ok("began") {
        client.go_on(Duration::from_millis(5));
    }
    (client, told)
}

#[test]
fn t_handler_02_a_cancel_reaches_the_tool() {
    let (mut client, told) = with_a_script();
    client.send(&json!({
        "jsonrpc": "2.0", "method": "notifications/cancelled", "params": { "requestId": "script" },
    }));
    client.request("tools/call", json!({ "name": "get_model", "arguments": {} }));
    assert_eq!(told.recv_timeout(PATIENCE), Ok("cancelled"));
}

#[test]
fn t_handler_02_a_call_that_the_transport_gives_up_is_cancelled() {
    let (client, told) = with_a_script();
    client.runtime.shutdown_background();
    assert_eq!(told.recv_timeout(PATIENCE), Ok("cancelled"));
}
