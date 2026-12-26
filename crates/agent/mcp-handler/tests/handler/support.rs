use std::{
    sync::{Arc, Mutex, mpsc::Sender},
    thread,
    time::{Duration, Instant},
};

use allsmith_agent_tools::{CancelFlag, ToolDispatcher, ToolError, ToolOutput};
use allsmith_mcp_handler::McpHandler;
use rmcp::ServiceExt;
use serde_json::{Value, json};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader, DuplexStream, Lines, ReadHalf, WriteHalf, duplex, split},
    runtime::{Builder, Runtime},
    time::{sleep, timeout},
};

const PATIENCE: Duration = Duration::from_secs(20);

/// Answers in place of the real tools, and tells how a script ended.
pub struct PlayedTools {
    pub scripts: Mutex<Sender<&'static str>>,
}

impl ToolDispatcher for PlayedTools {
    fn dispatch_cancellable(&self, tool: &str, arguments: Value, cancel: &CancelFlag) -> Result<ToolOutput, ToolError> {
        match tool {
            "render_view" => Ok(ToolOutput::Image { png_base64: "iVBORw0KGgo=".to_owned() }),
            "undo" => Err(ToolError {
                code: "STALE_REVISION".to_owned(),
                message: "read again".to_owned(),
                details: json!({ "current_revision": 7 }),
            }),
            "redo" => panic!("a tool that is broken"),
            "run_script" => {
                let tell = |what| self.scripts.lock().unwrap().send(what).unwrap();
                tell("began");
                let started = Instant::now();
                while !cancel.is_cancelled() && started.elapsed() < PATIENCE {
                    thread::sleep(Duration::from_millis(1));
                }
                tell(if cancel.is_cancelled() { "cancelled" } else { "forgotten" });
                Ok(ToolOutput::Json { value: Value::Null })
            }
            _ => Ok(ToolOutput::Json { value: json!({ "tool": tool, "arguments": arguments }) }),
        }
    }
}

pub struct Client {
    pub runtime: Runtime,
    lines: Lines<BufReader<ReadHalf<DuplexStream>>>,
    input: WriteHalf<DuplexStream>,
}

impl Client {
    pub fn of(tools: PlayedTools) -> Self {
        let runtime = Builder::new_current_thread().enable_time().build().unwrap();
        let (ours, theirs) = duplex(1024 * 1024);
        runtime.spawn(async move {
            let running = McpHandler::new(Arc::new(tools)).serve(theirs).await.unwrap();
            running.waiting().await.unwrap();
        });
        let (reader, input) = split(ours);
        let mut client = Self { runtime, lines: BufReader::new(reader).lines(), input };
        let hello = json!({
            "protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": { "name": "test", "version": "1" },
        });
        let welcome = client.request("initialize", hello);
        assert_eq!(welcome["result"]["serverInfo"]["name"], "allsmith", "{welcome}");
        client.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
        client
    }

    pub fn send(&mut self, message: &Value) {
        self.runtime.block_on(async {
            self.input.write_all(format!("{message}\n").as_bytes()).await.unwrap();
            self.input.flush().await.unwrap();
        });
    }

    pub fn receive(&mut self) -> Value {
        let line = self.runtime.block_on(async { timeout(PATIENCE, self.lines.next_line()).await });
        serde_json::from_str(&line.expect("no answer").unwrap().expect("the server hung up")).unwrap()
    }

    pub fn request(&mut self, method: &str, params: Value) -> Value {
        self.send(&json!({ "jsonrpc": "2.0", "id": method, "method": method, "params": params }));
        let answer = self.receive();
        assert_eq!(answer["id"], method, "{answer}");
        answer
    }

    /// Lets the server work without waiting for an answer.
    pub fn go_on(&self, time: Duration) {
        self.runtime.block_on(async { sleep(time).await });
    }
}
