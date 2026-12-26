//! The server behind the port, played.

use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    time::Duration,
};

use allsmith_agent_port::{AgentPort, Key, Limits};
use hyper::http::request::Parts;
use rmcp::{
    ErrorData, RoleServer, ServerHandler,
    model::{CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, ServerCapabilities, ServerConfig},
    service::RequestContext,
};
use serde_json::{Value, json};
use tokio::{select, time::sleep};

pub const PATIENCE: Duration = Duration::from_secs(20);

#[derive(Clone)]
struct PlayedServer {
    calls: Arc<AtomicUsize>,
    waiting: Sender<&'static str>,
}

/// Tells when a call is over, also when it is dropped half way.
struct Waiting(Sender<&'static str>);

impl Drop for Waiting {
    fn drop(&mut self) {
        // Nobody listens any more once a test has ended.
        let _ = self.0.send("over");
    }
}

impl ServerHandler for PlayedServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build()).with_instructions("played")
    }

    /// `echo` returns what arrived, `wait` works for as many milliseconds as it is told.
    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        self.calls.fetch_add(1, Ordering::Relaxed);
        let arguments = Value::Object(request.arguments.unwrap_or_default());
        if request.name == "wait" {
            let _waiting = Waiting(self.waiting.clone());
            self.waiting.send("began").unwrap();
            let time = Duration::from_millis(arguments["ms"].as_u64().unwrap());
            select! {
                () = sleep(time) => {}
                () = context.ct.cancelled() => {}
            }
        }
        let headers = &context.extensions.get::<Parts>().unwrap().headers;
        let seen: Vec<&str> = headers.keys().map(|name| name.as_str()).collect();
        let text = json!({ "arguments": arguments, "headers": seen }).to_string();
        Ok(CallToolResult::success(vec![ContentBlock::text(text)]).into())
    }
}

/// An open port with a server that is played behind it.
pub struct Rig {
    pub port: Option<AgentPort>,
    pub number: u16,
    pub key: String,
    calls: Arc<AtomicUsize>,
    waiting: Receiver<&'static str>,
}

impl Rig {
    pub fn new() -> Self {
        Self::within(Limits::default())
    }

    pub fn within(limits: Limits) -> Self {
        let (tell, waiting) = mpsc::channel();
        let calls = Arc::new(AtomicUsize::new(0));
        let key = Key::random().unwrap();
        let text = key.as_str().to_owned();
        let server = PlayedServer { calls: Arc::clone(&calls), waiting: tell };
        let port = AgentPort::open(0, key, limits, server).unwrap();
        Self { number: port.number(), port: Some(port), key: text, calls, waiting }
    }

    /// How many calls have reached the server behind the port.
    pub fn calls(&self) -> usize {
        self.calls.load(Ordering::Relaxed)
    }

    /// Waits until the tool `wait` says this.
    pub fn hear(&self, what: &str) {
        assert_eq!(self.waiting.recv_timeout(PATIENCE / 2), Ok(what));
    }

    pub fn close(&mut self) {
        self.port.take();
    }
}
