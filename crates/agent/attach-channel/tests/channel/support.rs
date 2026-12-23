use std::{
    path::Path,
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use allsmith_agent_tools::{CancelFlag, ToolDispatcher, ToolError, ToolOutput};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// Long enough for any test, but an end for one that would hang.
const PATIENCE: Duration = Duration::from_secs(10);

/// `echo` returns its arguments, `refuse` fails, `wait` blocks until released, `script` until it is
/// cancelled, `big` returns `bytes` characters, and `is_cancelled` says whether it was.
#[derive(Default)]
pub struct FakeTools {
    pub calls: AtomicUsize,
    waiting: Mutex<Waiting>,
    changed: Condvar,
}

#[derive(Default)]
struct Waiting {
    started: bool,
    released: bool,
    cancelled: bool,
}

impl FakeTools {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn wait_until_blocked(&self) {
        let waiting = self.waiting.lock().unwrap();
        drop(self.changed.wait_while(waiting, |state| !state.started).unwrap());
    }

    pub fn release(&self) {
        self.waiting.lock().unwrap().released = true;
        self.changed.notify_all();
    }

    pub fn wait_until_cancelled(&self) {
        let waiting = self.waiting.lock().unwrap();
        let (waiting, _) = self.changed.wait_timeout_while(waiting, PATIENCE, |state| !state.cancelled).unwrap();
        assert!(waiting.cancelled, "the script was not cancelled");
    }

    fn start(&self) {
        self.waiting.lock().unwrap().started = true;
        self.changed.notify_all();
    }
}

impl ToolDispatcher for FakeTools {
    fn dispatch_cancellable(&self, tool: &str, arguments: Value, cancel: &CancelFlag) -> Result<ToolOutput, ToolError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        match tool {
            "echo" => Ok(ToolOutput::Json { value: arguments }),
            "is_cancelled" => Ok(ToolOutput::Json { value: json!(cancel.is_cancelled()) }),
            "wait" => {
                self.start();
                let waiting = self.waiting.lock().unwrap();
                drop(self.changed.wait_while(waiting, |state| !state.released).unwrap());
                Ok(ToolOutput::Json { value: Value::Null })
            }
            "script" => {
                self.start();
                let started = Instant::now();
                while !cancel.is_cancelled() {
                    assert!(started.elapsed() < PATIENCE, "nobody cancelled the script");
                    thread::sleep(Duration::from_millis(1));
                }
                self.waiting.lock().unwrap().cancelled = true;
                self.changed.notify_all();
                Err(ToolError {
                    code: "CANCELLED".to_owned(),
                    message: "the script was cancelled".to_owned(),
                    details: Value::Null,
                })
            }
            "big" => {
                let bytes = arguments["bytes"].as_u64().unwrap() as usize;
                Ok(ToolOutput::Json { value: Value::String("x".repeat(bytes)) })
            }
            "panic" => panic!("a tool bug"),
            _ => Err(ToolError {
                code: "BUILD_FAILED".to_owned(),
                message: "the fillet is too large".to_owned(),
                details: json!({ "radius": 5 }),
            }),
        }
    }
}

/// The bytes of one message, for clients that do not follow the rules.
pub fn frame(message: &Value) -> Vec<u8> {
    let body = message.to_string();
    [&(body.len() as u32).to_le_bytes()[..], body.as_bytes()].concat()
}

/// Worked out here again, so that a change of the name is noticed.
pub fn pipe_name(folder: &Path) -> String {
    let canonical = folder.canonicalize().unwrap().to_str().unwrap().to_lowercase();
    let digest: String = Sha256::digest(canonical.as_bytes()).iter().map(|byte| format!("{byte:02x}")).collect();
    format!(r"\\.\pipe\allsmith-agent-{digest}")
}
