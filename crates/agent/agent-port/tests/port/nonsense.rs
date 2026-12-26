use serde_json::json;

use crate::{
    http::{Connection, Request},
    server::Rig,
};

const LARGEST: usize = 32 * 1024 * 1024;

fn assert_works(rig: &Rig) {
    assert_eq!(Request::call(rig, "echo", json!({ "still": "here" })).send(rig).echo()["arguments"]["still"], "here");
}

#[test]
fn t_port_05_a_request_that_is_too_large_is_refused() {
    let rig = Rig::new();
    let mut announced = Connection::to(&rig);
    let head = Request::call(&rig, "echo", json!({})).with("Content-Length", &(LARGEST + 1).to_string()).head();
    announced.write(&head);
    assert_eq!(announced.answer().status, 413);

    let mut in_pieces = Connection::to(&rig);
    in_pieces.write(&Request::call(&rig, "echo", json!({})).with("Transfer-Encoding", "chunked").head());
    let piece = " ".repeat(LARGEST / 8);
    for _ in 0..8 {
        in_pieces.write(&format!("{:x}\r\n{piece}\r\n", piece.len()));
    }
    in_pieces.write("1\r\n ");
    assert_eq!(in_pieces.answer().status, 413);
    assert_eq!(rig.calls(), 0);
    assert_works(&rig);
}

#[test]
fn t_port_05_a_request_of_the_largest_size_is_read() {
    let rig = Rig::new();
    let mut request = Request::call(&rig, "echo", json!({ "still": "here" }));
    request.body.push_str(&" ".repeat(LARGEST - request.body.len()));
    assert_eq!(request.send(&rig).echo()["arguments"]["still"], "here");
}

#[test]
fn t_port_05_what_is_no_message_gets_an_error() {
    let rig = Rig::new();
    let deep =
        format!(r#"{{"jsonrpc":"2.0","id":1,"method":"ping","params":{}1{}}}"#, "[".repeat(200), "]".repeat(200));
    for (body, code) in [("{ no JSON", -32700), ("", -32700), (&deep, -32700), ("[1, 2]", -32600), ("{}", -32600)] {
        let mut request = Request::call(&rig, "echo", json!({}));
        body.clone_into(&mut request.body);
        let answer = request.send(&rig);
        assert_eq!((answer.status, &answer.json()["error"]["code"]), (400, &json!(code)), "{body}");
    }
    assert_eq!(rig.calls(), 0);
    assert_works(&rig);
}

#[test]
fn t_port_05_other_places_and_methods_are_refused() {
    let rig = Rig::new();
    for (line, status) in [
        ("POST / HTTP/1.1", 404),
        ("POST /mcp/ HTTP/1.1", 404),
        ("POST /MCP HTTP/1.1", 404),
        ("POST /mcp/../mcp HTTP/1.1", 404),
        ("GET /.well-known/oauth-protected-resource HTTP/1.1", 404),
        ("GET /mcp HTTP/1.1", 405),
        ("DELETE /mcp HTTP/1.1", 405),
        ("PUT /mcp HTTP/1.1", 405),
    ] {
        assert_eq!(Request::call(&rig, "echo", json!({})).line(line).send(&rig).status, status, "{line}");
    }
    assert_eq!(rig.calls(), 0);
    assert_works(&rig);
}

#[test]
fn t_port_05_what_is_no_http_does_no_harm() {
    let rig = Rig::new();
    let mut half = Connection::to(&rig);
    half.write("POST /mcp HTTP/1.1\r\nHost: 127.");
    assert_works(&rig);
    drop(half);
    for text in ["hello\r\n\r\n", "\0\0\0\u{1}\r\n\r\n", "POST /mcp HTTP/9.9\r\n\r\n"] {
        let mut connection = Connection::to(&rig);
        connection.write(text);
        assert!(connection.is_closed(), "{text:?}");
    }
    let cut_off = Request::call(&rig, "echo", json!({})).with("Content-Length", "100").head() + "{";
    Connection::to(&rig).write(&cut_off);
    assert_works(&rig);
    assert_eq!(rig.calls(), 2);
}
