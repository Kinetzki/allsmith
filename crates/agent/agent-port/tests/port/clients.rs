use std::thread;

use serde_json::{Value, json};

use crate::{
    http::{Answer, Connection, Request},
    server::Rig,
};

const WITH_HANDSHAKE: [&str; 4] = ["2024-11-05", "2025-03-26", "2025-06-18", "2025-11-25"];

fn message(id: u32, method: &str, params: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })
}

fn assert_no_session(answer: &Answer) {
    assert_eq!(answer.header("mcp-session-id"), None, "{answer:?}");
}

#[test]
fn t_port_01_a_client_of_every_older_version_uses_a_tool_after_its_handshake() {
    let rig = Rig::new();
    for version in WITH_HANDSHAKE {
        let mut connection = Connection::to(&rig);
        let mut ask = |body: &Value| {
            connection.write(&Request::new(&rig, body).with("MCP-Protocol-Version", version).text());
            let answer = connection.answer();
            assert_no_session(&answer);
            answer
        };
        let client = json!({ "name": "test", "version": "1" });
        let hello = json!({ "protocolVersion": version, "capabilities": {}, "clientInfo": client });
        let welcome = ask(&message(0, "initialize", hello)).json();
        assert_eq!(welcome["result"]["protocolVersion"], version, "{welcome}");
        assert_eq!(welcome["result"]["instructions"], "played", "{welcome}");
        assert_eq!(ask(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })).status, 202);

        let answer = ask(&message(7, "tools/call", json!({ "name": "echo", "arguments": { "version": version } })));
        assert_eq!(answer.json()["id"], 7);
        assert_eq!(answer.header("content-type"), Some("application/json"));
        assert_eq!(answer.echo()["arguments"]["version"], version);
    }
}

#[test]
fn t_port_01_a_client_of_the_newest_version_needs_no_handshake() {
    const VERSION: &str = "2026-07-28";
    let rig = Rig::new();
    let about = json!({
        "io.modelcontextprotocol/protocolVersion": VERSION,
        "io.modelcontextprotocol/clientInfo": { "name": "test", "version": "1" },
        "io.modelcontextprotocol/clientCapabilities": {},
    });
    let asked = Request::new(&rig, &message(1, "server/discover", json!({ "_meta": about })));
    let answer = asked.with("MCP-Protocol-Version", VERSION).with("Mcp-Method", "server/discover").send(&rig);
    assert_no_session(&answer);
    let versions = &answer.json()["result"]["supportedVersions"];
    assert!(versions.as_array().unwrap().contains(&json!(VERSION)), "{answer:?}");

    let params = json!({ "name": "echo", "arguments": { "wall": 3 }, "_meta": about });
    let asked = Request::new(&rig, &message(2, "tools/call", params)).with("MCP-Protocol-Version", VERSION);
    let answer = asked.with("Mcp-Method", "tools/call").with("Mcp-Name", "echo").send(&rig);
    assert_no_session(&answer);
    assert_eq!(answer.echo()["arguments"], json!({ "wall": 3 }));
}

#[test]
fn t_port_01_a_single_request_without_any_protocol_around_it_works() {
    let rig = Rig::new();
    let answer = Request::call(&rig, "echo", json!({ "name": "⌀ 3" })).send(&rig);
    assert_no_session(&answer);
    assert_eq!(answer.echo()["arguments"], json!({ "name": "⌀ 3" }));

    let by_name = Request::call(&rig, "echo", json!({})).without("Host");
    assert_eq!(by_name.with("Host", &format!("LocalHost:{}", rig.number)).send(&rig).status, 200);
    let url = rig.port.as_ref().unwrap().url();
    assert_eq!(url, format!("http://127.0.0.1:{}/mcp", rig.number));
}

#[test]
fn t_port_01_several_clients_each_get_their_own_answers() {
    let rig = Rig::new();
    // The slow call begins first and must not keep the others waiting.
    let mut slow = Connection::to(&rig);
    slow.write(&Request::call(&rig, "wait", json!({ "ms": 700 })).text());
    rig.hear("began");
    thread::scope(|scope| {
        for client in 0..8 {
            let mut connection = Connection::to(&rig);
            let texts: Vec<_> =
                (0..20).map(|turn| Request::call(&rig, "echo", json!({ "who": [client, turn] })).text()).collect();
            scope.spawn(move || {
                for (turn, text) in texts.iter().enumerate() {
                    connection.write(text);
                    assert_eq!(connection.answer().echo()["arguments"]["who"], json!([client, turn]));
                }
            });
        }
    });
    assert_eq!(rig.calls(), 161);
    assert_eq!(slow.answer().echo()["arguments"]["ms"], 700);
}
