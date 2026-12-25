//! A small MCP client for tests. It also checks that stdout carries nothing but protocol messages.

use std::{
    env,
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{self, Receiver},
    thread::{self, JoinHandle},
    time::Duration,
};

use serde_json::{Value, json};

const PATIENCE: Duration = Duration::from_secs(60);

pub struct Client {
    server: Child,
    input: Option<ChildStdin>,
    lines: Receiver<String>,
    log: Option<JoinHandle<String>>,
    next_id: u64,
}

impl Client {
    pub fn start(server: &Path, folder: &Path) -> Self {
        Self::without_handshake(server, folder).greeted()
    }

    /// Without what this computer has for building, so that a library or program that does not ship is missed.
    pub fn start_shipped(server: &Path, folder: &Path) -> Self {
        let system = PathBuf::from(env::var_os("SystemRoot").unwrap()).join("System32");
        let mut server = Command::new(server);
        server.env("PATH", system).env_remove("JAVA_HOME");
        Self::spawn(server, folder).greeted()
    }

    pub fn without_handshake(server: &Path, folder: &Path) -> Self {
        Self::spawn(Command::new(server), folder)
    }

    fn greeted(mut self) -> Self {
        let hello = json!({
            "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "test", "version": "1" },
        });
        let welcome = self.request("initialize", hello);
        assert_eq!(welcome["result"]["serverInfo"]["name"], "allsmith", "{welcome}");
        self.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }).to_string());
        self
    }

    fn spawn(mut server: Command, folder: &Path) -> Self {
        let mut server = server
            .arg("--project")
            .arg(folder)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let input = server.stdin.take();
        let output = BufReader::new(server.stdout.take().unwrap());
        let mut errors = server.stderr.take().unwrap();
        let (sender, lines) = mpsc::channel();
        thread::spawn(move || {
            for line in output.lines() {
                if sender.send(line.unwrap()).is_err() {
                    return;
                }
            }
        });
        let log = thread::spawn(move || {
            let mut text = String::new();
            errors.read_to_string(&mut text).unwrap();
            text
        });
        Self { server, input, lines, log: Some(log), next_id: 1 }
    }

    pub fn send(&mut self, line: &str) {
        let input = self.input.as_mut().unwrap();
        input.write_all(line.as_bytes()).unwrap();
        input.write_all(b"\n").unwrap();
        input.flush().unwrap();
    }

    pub fn receive(&self) -> Value {
        let line = self.lines.recv_timeout(PATIENCE).expect("the server does not answer");
        let message: Value = serde_json::from_str(&line).unwrap_or_else(|_| panic!("not a message: {line}"));
        assert_eq!(message["jsonrpc"], "2.0", "{line}");
        message
    }

    /// Sends a request and returns the whole answer.
    pub fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next_id;
        self.next_id += 1;
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }).to_string());
        let answer = self.receive();
        assert_eq!(answer["id"], id, "{answer}");
        answer
    }

    /// The value a tool returned, or its error as `{code, message, details}`.
    pub fn call(&mut self, tool: &str, arguments: Value) -> Result<Value, Value> {
        let answer = self.request("tools/call", json!({ "name": tool, "arguments": arguments }));
        let result = &answer["result"];
        let text = result["content"][0]["text"].as_str().unwrap_or_else(|| panic!("no text in {answer}"));
        let value: Value = serde_json::from_str(text).unwrap();
        if result["isError"] == true { Err(value) } else { Ok(value) }
    }

    /// Hangs up, waits for the server to end, and returns its log.
    pub fn finish(mut self) -> String {
        self.input.take();
        assert!(self.server.wait().unwrap().success());
        assert_eq!(self.lines.recv_timeout(PATIENCE).ok(), None, "a message nobody asked for");
        self.log.take().unwrap().join().unwrap()
    }
}

impl Drop for Client {
    /// Only does something when a test failed half way.
    fn drop(&mut self) {
        let _ = self.server.kill();
        let _ = self.server.wait();
    }
}
