use std::{path::Path, process::Command};

use allsmith_agent_tools::{GUIDE, tool_definitions};
use allsmith_mcp_test_client::Client;
use serde_json::{Value, json};

use crate::{SERVER, start};

#[test]
fn the_handshake_and_the_tool_list_need_no_project() {
    let folder = tempfile::tempdir().unwrap();
    let _elsewhere = allsmith_project_store::FolderRepository::open(folder.path()).unwrap();
    let mut client = Client::without_handshake(Path::new(SERVER), folder.path());
    let hello = json!({
        "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "test", "version": "1" },
    });
    let welcome = client.request("initialize", hello);
    assert_eq!(welcome["result"]["instructions"], GUIDE);
    assert!(welcome["result"]["capabilities"]["tools"].is_object());

    let listed = client.request("tools/list", json!({}));
    let tools = listed["result"]["tools"].as_array().unwrap();
    let definitions = tool_definitions();
    assert_eq!(tools.len(), definitions.len());
    for (tool, definition) in tools.iter().zip(definitions) {
        assert_eq!((&tool["name"], &tool["description"]), (&json!(definition.name), &json!(definition.description)));
        assert_eq!(tool["inputSchema"], definition.input_schema);
        assert_eq!(tool["annotations"]["readOnlyHint"], definition.read_only);
    }
    let only_add: Vec<_> = tools
        .iter()
        .filter(|tool| tool["annotations"]["readOnlyHint"] == false && tool["annotations"]["destructiveHint"] == false)
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    let expected = [
        "show_in_app",
        "restore_project",
        "add_part",
        "add_assembly",
        "add_drawing",
        "add_sketch",
        "add_feature",
        "make_part",
        "add_to_library",
        "add_shape",
        "add_circuit",
        "add_board",
        "import_step",
        "import_kicad",
    ];
    assert_eq!(only_add, expected);
    client.finish();
}

#[test]
fn t_mcp_05_bad_messages_are_answered_and_survived() {
    let folder = tempfile::tempdir().unwrap();
    let mut client = start(folder.path());
    let deep =
        format!(r#"{{"jsonrpc":"2.0","id":89,"method":"ping","params":{}1{}}}"#, "[".repeat(200), "]".repeat(200));
    for (bad, code) in [
        ("{ this is not JSON", -32600),
        ("[1, 2]", -32600),
        (r#"{"jsonrpc":"2.0","id":87,"method":"tools/call","params":{"name":"\ud800"}}"#, -32600),
        (r#"{"jsonrpc":"2.0","id":88,"method":"ping","params":{"size":1e999}}"#, -32600),
        (&deep, -32600),
        (r#"{"jsonrpc":"2.0","id":90,"method":"tools/call","params":{"name":"save","arguments":{}}}"#, -32602),
        (r#"{"jsonrpc":"2.0","id":91,"method":"no/such/method"}"#, -32601),
    ] {
        client.send(bad);
        let answer = client.receive();
        assert_eq!(answer["error"]["code"], code, "{bad}: {answer}");
    }
    client.send(r#"{"jsonrpc":"2.0","id":92,"method":"tools/call","params":{"name":"get_model","arguments":[1]}}"#);
    assert_ne!(client.receive()["error"], Value::Null);

    let refused = client.call("get_model", json!({ "speed": 1 })).unwrap_err();
    assert_eq!(refused["code"], "INVALID_ARGS");
    client.call("project_info", json!({})).unwrap();
    client.finish();
}

#[test]
fn a_missing_folder_is_refused_before_the_server_starts() {
    let folder = tempfile::tempdir().unwrap();
    let typo = folder.path().join("typo");
    let run = Command::new(SERVER).arg("--project").arg(&typo).output().unwrap();
    assert_eq!(run.status.code(), Some(2));
    assert!(run.stdout.is_empty());
    assert!(String::from_utf8_lossy(&run.stderr).contains("does not exist"));
    assert!(!typo.exists());
}
