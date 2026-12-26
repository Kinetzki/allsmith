use std::sync::{Mutex, mpsc};

use allsmith_agent_tools::{GUIDE, tool_definitions};
use serde_json::{Value, json};

use crate::support::{Client, PlayedTools};

fn client() -> Client {
    Client::of(PlayedTools { scripts: Mutex::new(mpsc::channel().0) })
}

#[test]
fn t_handler_01_every_tool_is_listed_with_its_schema_and_hints() {
    let mut client = client();
    let hello = json!({
        "protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": { "name": "test", "version": "1" },
    });
    assert_eq!(client.request("initialize", hello)["result"]["instructions"], GUIDE);

    let listed = client.request("tools/list", json!({}));
    let tools = listed["result"]["tools"].as_array().unwrap();
    let definitions = tool_definitions();
    assert_eq!(tools.len(), definitions.len());
    for (tool, definition) in tools.iter().zip(definitions) {
        assert_eq!((&tool["name"], &tool["description"]), (&json!(definition.name), &json!(definition.description)));
        assert_eq!(tool["inputSchema"], definition.input_schema);
        let hints = &tool["annotations"];
        assert_eq!(hints["readOnlyHint"], definition.read_only);
        assert_eq!(hints["destructiveHint"], !definition.read_only && !definition.additive, "{tool}");
        assert_eq!(hints["openWorldHint"], false);
    }
}

#[test]
fn t_handler_01_results_pictures_and_errors_arrive_as_they_are() {
    let mut client = client();
    let arguments = json!({ "item": { "type": "part", "id": "⌀" } });
    let answer = client.request("tools/call", json!({ "name": "get_model", "arguments": arguments }));
    let text = answer["result"]["content"][0]["text"].as_str().unwrap();
    let value: Value = serde_json::from_str(text).unwrap();
    assert_eq!(value, json!({ "tool": "get_model", "arguments": arguments }));

    let without = client.request("tools/call", json!({ "name": "project_info" }));
    let text = without["result"]["content"][0]["text"].as_str().unwrap();
    assert!(text.contains(r#""arguments":{}"#), "{text}");

    let picture = client.request("tools/call", json!({ "name": "render_view", "arguments": {} }));
    let image = json!({ "type": "image", "data": "iVBORw0KGgo=", "mimeType": "image/png" });
    assert_eq!(picture["result"]["content"], json!([image]));

    let refused = client.request("tools/call", json!({ "name": "undo", "arguments": {} }));
    let expected = json!({ "code": "STALE_REVISION", "message": "read again", "details": { "current_revision": 7 } });
    assert_eq!((&refused["result"]["isError"], &refused["result"]["structuredContent"]), (&json!(true), &expected));
}

#[test]
fn t_handler_01_an_unknown_or_a_broken_tool_does_no_harm() {
    let mut client = client();
    let unknown = client.request("tools/call", json!({ "name": "save", "arguments": {} }));
    assert_eq!(unknown["error"]["code"], -32602, "{unknown}");

    let broken = client.request("tools/call", json!({ "name": "redo", "arguments": {} }));
    let error = &broken["result"]["structuredContent"];
    assert_eq!((&broken["result"]["isError"], &error["code"]), (&json!(true), &json!("INTERNAL")), "{broken}");
    assert!(!broken.to_string().contains("a tool that is broken"), "{broken}");

    let next = client.request("tools/call", json!({ "name": "get_model", "arguments": {} }));
    assert_eq!(next["result"]["isError"], false, "{next}");
}
