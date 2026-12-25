#![allow(dead_code)]

use allsmith_script_sandbox::{CancelFlag, HostError, Limits, ScriptError, ScriptOutput, ToolHost, run};
use serde_json::{Value, json};

/// Records every call. `refuse` always fails, `echo` returns its arguments.
#[derive(Default)]
pub struct RecordingHost {
    pub calls: Vec<(String, Value)>,
    pub logs: Vec<String>,
}

impl ToolHost for RecordingHost {
    fn tools(&self) -> Vec<String> {
        vec!["echo".to_owned(), "refuse".to_owned()]
    }

    fn call(&mut self, tool: &str, arguments: Value) -> Result<Value, HostError> {
        self.calls.push((tool.to_owned(), arguments.clone()));
        match tool {
            "echo" => Ok(json!({ "echoed": arguments })),
            _ => Err(HostError { code: "BUILD_FAILED".to_owned(), message: "the fillet is too large".to_owned() }),
        }
    }

    fn log(&mut self, line: &str) {
        self.logs.push(line.to_owned());
    }
}

pub fn run_with(source: &str, host: &mut RecordingHost, limits: Limits) -> Result<ScriptOutput, ScriptError> {
    run(source, host, limits, &CancelFlag::default())
}

pub fn run_script(source: &str) -> Result<ScriptOutput, ScriptError> {
    run_with(source, &mut RecordingHost::default(), Limits::default())
}

pub fn failure(line: u32, code: Option<&str>, message: &str) -> ScriptError {
    ScriptError::Failed { line: Some(line), code: code.map(str::to_owned), message: message.to_owned() }
}
