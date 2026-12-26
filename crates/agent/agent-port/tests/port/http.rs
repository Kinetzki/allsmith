//! As much HTTP as the tests need, by hand, so that they can also send what no library would.

use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, TcpStream},
};

use serde_json::{Value, json};

use crate::server::{PATIENCE, Rig};

pub struct Request {
    line: String,
    headers: Vec<(String, String)>,
    pub body: String,
}

#[derive(Debug)]
pub struct Answer {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

pub struct Connection(BufReader<TcpStream>);

impl Request {
    /// What a program sends that knows the key.
    pub fn new(rig: &Rig, body: &Value) -> Self {
        let headers = [
            ("Host", format!("127.0.0.1:{}", rig.number)),
            ("Authorization", format!("Bearer {}", rig.key)),
            ("Accept", "application/json, text/event-stream".to_owned()),
            ("Content-Type", "application/json".to_owned()),
        ];
        Self {
            line: "POST /mcp HTTP/1.1".to_owned(),
            headers: headers.map(|(name, value)| (name.to_owned(), value)).into(),
            body: body.to_string(),
        }
    }

    pub fn call(rig: &Rig, tool: &str, arguments: Value) -> Self {
        let params = json!({ "name": tool, "arguments": arguments });
        Self::new(rig, &json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": params }))
    }

    pub fn line(mut self, line: &str) -> Self {
        line.clone_into(&mut self.line);
        self
    }

    pub fn with(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.to_owned(), value.to_owned()));
        self
    }

    pub fn without(mut self, name: &str) -> Self {
        self.headers.retain(|(other, _)| other != name);
        self
    }

    pub fn head(&self) -> String {
        let headers = self.headers.iter().map(|(name, value)| format!("{name}: {value}\r\n"));
        format!("{}\r\n{}\r\n", self.line, headers.collect::<String>())
    }

    pub fn text(self) -> String {
        let length = self.body.len().to_string();
        let whole = self.with("Content-Length", &length);
        whole.head() + &whole.body
    }

    /// Sends the request over a connection of its own.
    pub fn send(self, rig: &Rig) -> Answer {
        let mut connection = Connection::to(rig);
        connection.write(&self.text());
        connection.answer()
    }
}

impl Answer {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(other, _)| other.eq_ignore_ascii_case(name)).map(|(_, value)| value.as_str())
    }

    pub fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or_else(|_| panic!("no JSON: {self:?}"))
    }

    /// What the tool `echo` returned.
    pub fn echo(&self) -> Value {
        assert_eq!(self.status, 200, "{self:?}");
        let answer = self.json();
        let text = answer["result"]["content"][0]["text"].as_str().unwrap_or_else(|| panic!("no text in {answer}"));
        serde_json::from_str(text).unwrap()
    }
}

impl Connection {
    pub fn to(rig: &Rig) -> Self {
        let stream = TcpStream::connect((Ipv4Addr::LOCALHOST, rig.number)).unwrap();
        stream.set_read_timeout(Some(PATIENCE)).unwrap();
        stream.set_write_timeout(Some(PATIENCE)).unwrap();
        Self(BufReader::new(stream))
    }

    pub fn write(&mut self, text: &str) {
        self.0.get_mut().write_all(text.as_bytes()).unwrap();
    }

    pub fn answer(&mut self) -> Answer {
        let mut line = || {
            let mut line = String::new();
            self.0.read_line(&mut line).unwrap();
            line.trim_end().to_owned()
        };
        let first = line();
        let status = first.split(' ').nth(1).and_then(|status| status.parse().ok());
        let mut headers = Vec::new();
        while let Some((name, value)) = line().split_once(": ") {
            headers.push((name.to_owned(), value.to_owned()));
        }
        let mut answer =
            Answer { status: status.unwrap_or_else(|| panic!("no HTTP: {first:?}")), headers, body: String::new() };
        let length = answer.header("content-length").map_or(0, |length| length.parse().unwrap());
        self.0.by_ref().take(length).read_to_string(&mut answer.body).unwrap();
        answer
    }

    /// Waits until the other side has closed the connection. What it still sends on the way is let go.
    pub fn is_closed(&mut self) -> bool {
        let mut rest = Vec::new();
        match self.0.read_to_end(&mut rest) {
            Ok(_) => true,
            Err(error) => error.kind() == std::io::ErrorKind::ConnectionReset,
        }
    }
}
