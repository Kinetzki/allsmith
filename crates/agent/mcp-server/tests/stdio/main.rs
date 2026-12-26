//! The built `cad-mcp` program, driven over its real stdin and stdout.

mod attached;
mod both_ways;
mod headless;
mod protocol;

use std::{path::Path, thread, time::Duration};

use allsmith_mcp_test_client::Client;
use serde_json::{Value, json};

const SERVER: &str = env!("CARGO_BIN_EXE_cad-mcp");

fn start(folder: &Path) -> Client {
    Client::start(Path::new(SERVER), folder)
}

/// Nobody answers a request that was cancelled, so there is nothing to receive afterwards.
fn start_and_cancel_script(client: &mut Client, arguments: Value) {
    start_script(client, arguments);
    let which = json!({ "requestId": "script", "reason": "the user pressed Escape" });
    client.send(&json!({ "jsonrpc": "2.0", "method": "notifications/cancelled", "params": which }).to_string());
}

/// Returns while the script is running.
fn start_script(client: &mut Client, arguments: Value) {
    let call = json!({ "name": "run_script", "arguments": arguments });
    client.send(&json!({ "jsonrpc": "2.0", "id": "script", "method": "tools/call", "params": call }).to_string());
    thread::sleep(Duration::from_millis(300));
}
