use std::{
    io::{self, Read, Write},
    net::{SocketAddr, TcpStream},
    time::Duration,
};

use serde_json::{Value, json};

use crate::replies;

/// Windows goes on trying for two seconds where nobody listens.
const CONNECTING: Duration = Duration::from_millis(500);
const PATIENCE: Duration = Duration::from_secs(60);

/// A program that knows nothing but an address, the header that goes with it, and HTTP. Each message goes over a
/// connection of its own.
#[derive(Clone)]
pub struct PortClient {
    place: SocketAddr,
    path: String,
    authorization: String,
}

impl PortClient {
    pub fn new(url: &str, authorization: &str) -> Self {
        let (place, path) = url.strip_prefix("http://").and_then(|rest| rest.split_once('/')).unwrap();
        Self { place: place.parse().unwrap(), path: format!("/{path}"), authorization: authorization.to_owned() }
    }

    /// The connection on which a message was sent. Dropping it is how a client gives up.
    pub fn send(&self, message: &Value) -> io::Result<TcpStream> {
        let body = message.to_string();
        let mut connection = TcpStream::connect_timeout(&self.place, CONNECTING)?;
        connection.set_read_timeout(Some(PATIENCE))?;
        let Self { place, path, authorization } = self;
        let head = [
            format!("POST {path} HTTP/1.1"),
            format!("Host: {place}"),
            format!("Authorization: {authorization}"),
            "Content-Type: application/json".to_owned(),
            "Accept: application/json, text/event-stream".to_owned(),
            format!("Content-Length: {}", body.len()),
            "Connection: close".to_owned(),
        ];
        connection.write_all(format!("{}\r\n\r\n{body}", head.join("\r\n")).as_bytes())?;
        Ok(connection)
    }

    /// The status of the answer and its text. Fails when nobody listens there.
    pub fn post(&self, message: &Value) -> io::Result<(u16, String)> {
        let mut answer = String::new();
        self.send(message)?.read_to_string(&mut answer)?;
        let (head, body) = answer.split_once("\r\n\r\n").unwrap_or_else(|| panic!("no HTTP: {answer}"));
        let status = head.split(' ').nth(1).and_then(|status| status.parse().ok());
        Ok((status.unwrap_or_else(|| panic!("no status: {head}")), body.to_owned()))
    }

    /// Sends a request and returns the whole answer.
    pub fn request(&self, method: &str, params: Value) -> Value {
        let (status, body) =
            self.post(&json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params })).unwrap();
        assert_eq!(status, 200, "{body}");
        serde_json::from_str(&body).unwrap_or_else(|_| panic!("not a message: {body}"))
    }

    /// The value a tool returned, or its error as `{code, message, details}`. It needs no handshake before.
    pub fn call(&self, tool: &str, arguments: Value) -> Result<Value, Value> {
        replies::outcome(&self.request("tools/call", json!({ "name": tool, "arguments": arguments })))
    }
}
