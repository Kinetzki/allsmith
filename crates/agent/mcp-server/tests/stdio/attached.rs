use std::{
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

use allsmith_agent_tools::{CancelFlag, ToolDispatcher, ToolError, ToolOutput};
use allsmith_attach_channel::AttachServer;
use allsmith_project_store::FolderRepository;
use serde_json::{Value, json};

use crate::{start, start_and_cancel_script};

/// Answers in place of the app, so a reply shows who was asked.
struct AppTools;

impl ToolDispatcher for AppTools {
    fn dispatch_cancellable(&self, tool: &str, arguments: Value, cancel: &CancelFlag) -> Result<ToolOutput, ToolError> {
        match tool {
            "run_script" => {
                let started = Instant::now();
                while !cancel.is_cancelled() && started.elapsed() < Duration::from_secs(20) {
                    thread::sleep(Duration::from_millis(1));
                }
                Ok(ToolOutput::Json { value: json!({ "cancelled": cancel.is_cancelled() }) })
            }
            "render_view" => Ok(ToolOutput::Image { png_base64: "iVBORw0KGgo=".to_owned() }),
            "undo" => Err(ToolError {
                code: "STALE_REVISION".to_owned(),
                message: "read again".to_owned(),
                details: json!({ "current_revision": 7 }),
            }),
            _ => Ok(ToolOutput::Json { value: json!({ "app": tool, "arguments": arguments }) }),
        }
    }
}

#[test]
fn t_mcp_01_t_seam_19_calls_reach_the_app_in_another_process() {
    let folder = tempfile::tempdir().unwrap();
    let _app = AttachServer::start(folder.path(), Arc::new(AppTools)).unwrap();
    let mut client = start(folder.path());
    let arguments = json!({ "item": { "type": "part", "id": "⌀" } });
    assert_eq!(client.call("get_model", arguments.clone()), Ok(json!({ "app": "get_model", "arguments": arguments })));

    let failed = client.request("tools/call", json!({ "name": "undo", "arguments": {} }));
    let expected = json!({ "code": "STALE_REVISION", "message": "read again", "details": { "current_revision": 7 } });
    assert_eq!((&failed["result"]["isError"], &failed["result"]["structuredContent"]), (&json!(true), &expected));

    let picture = client.request("tools/call", json!({ "name": "render_view" }));
    let image = json!({ "type": "image", "data": "iVBORw0KGgo=", "mimeType": "image/png" });
    assert_eq!(picture["result"]["content"], json!([image]));
    client.finish();
}

#[test]
fn t_script_09_a_cancel_reaches_the_app() {
    let folder = tempfile::tempdir().unwrap();
    let _app = AttachServer::start(folder.path(), Arc::new(AppTools)).unwrap();
    let mut client = start(folder.path());
    client.call("get_model", json!({})).unwrap();
    let begun = Instant::now();
    start_and_cancel_script(&mut client, json!({}));
    assert_eq!(client.call("get_model", json!({})).unwrap()["app"], "get_model");
    assert!(begun.elapsed() < Duration::from_secs(10), "the script went on: {:?}", begun.elapsed());
    client.finish();
}

#[test]
fn t_mcp_03_a_project_without_agent_access_says_how_to_switch_it_on() {
    let folder = tempfile::tempdir().unwrap();
    let app = FolderRepository::open(folder.path()).unwrap();
    let mut client = start(folder.path());
    for _ in 0..2 {
        let refused = client.call("get_model", json!({})).unwrap_err();
        assert_eq!(refused["code"], "PROJECT_LOCKED");
        let message = refused["message"].as_str().unwrap();
        assert!(message.contains("agent access") && message.contains("settings"), "{message}");
    }

    let _access = AttachServer::start(folder.path(), Arc::new(AppTools)).unwrap();
    assert_eq!(client.call("get_model", json!({})).unwrap()["app"], "get_model", "found without a restart");
    drop(app);
    client.finish();
}

#[test]
fn t_mcp_04_after_the_app_closed_there_is_no_fallback() {
    let folder = tempfile::tempdir().unwrap();
    let app = AttachServer::start(folder.path(), Arc::new(AppTools)).unwrap();
    let mut client = start(folder.path());
    client.call("get_model", json!({})).unwrap();
    drop(app);
    assert_eq!(client.call("get_model", json!({})).unwrap_err()["code"], "APP_DISCONNECTED");

    let _again = AttachServer::start(folder.path(), Arc::new(AppTools)).unwrap();
    assert_eq!(client.call("get_model", json!({})).unwrap_err()["code"], "APP_DISCONNECTED");
    client.finish();
    let entries: Vec<_> = std::fs::read_dir(folder.path()).unwrap().collect();
    assert!(entries.is_empty(), "the project was opened without the app: {entries:?}");
}
