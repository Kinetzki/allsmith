use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use serde_json::Value;
use thiserror::Error;

/// The only thing a script can reach outside its own memory.
pub trait ToolHost {
    /// Tool names offered to the script as functions on the global `design` object.
    fn tools(&self) -> Vec<String>;
    /// Names of tools that scripts cannot use, and `call` says what to do instead. The script does not see them in a list
    /// of its functions.
    fn tools_elsewhere(&self) -> Vec<String> {
        Vec::new()
    }
    fn call(&mut self, tool: &str, arguments: Value) -> Result<Value, HostError>;
    /// Receives each `console.log` line as it is written, so logs survive a script that fails.
    fn log(&mut self, _line: &str) {}
    /// Asked several times a second, so a script that calls no tools can be cancelled as well.
    fn is_cancelled(&self) -> bool {
        false
    }
}

/// Becomes a JavaScript exception with `code` and `message`.
#[derive(Debug, Clone, PartialEq, Error)]
#[error("{code}: {message}")]
pub struct HostError {
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub time: Duration,
    pub memory_bytes: usize,
    pub source_bytes: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self { time: Duration::from_secs(30), memory_bytes: 256 * 1024 * 1024, source_bytes: 256 * 1024 }
    }
}

/// Lets another thread stop a running script.
#[derive(Debug, Clone, Default)]
pub struct CancelFlag(Arc<AtomicBool>);

impl CancelFlag {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScriptOutput {
    pub result: Value,
    pub logs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum ScriptError {
    #[error("the script is over {limit} bytes")]
    SourceTooLarge { limit: usize },
    #[error("line {}: {message}", line.map_or("?".to_owned(), |l| l.to_string()))]
    Failed {
        line: Option<u32>,
        /// Set when a design command caused the failure.
        code: Option<String>,
        message: String,
    },
    #[error("the script ran longer than {} s", limit.as_secs())]
    Timeout { limit: Duration },
    #[error("the script used more than {limit_bytes} bytes of memory")]
    OutOfMemory { limit_bytes: usize },
    #[error("the script was cancelled")]
    Cancelled,
}
