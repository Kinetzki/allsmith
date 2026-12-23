use allsmith_script_sandbox::CancelFlag;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;

/// What an agent sees before calling a tool.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolDefinition {
    pub name: String,
    pub description: String,
    /// JSON Schema of the arguments object.
    pub input_schema: Value,
    pub read_only: bool,
    /// Leaves everything that was there before as it is.
    pub additive: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ToolOutput {
    Json {
        value: Value,
    },
    /// Base64-encoded PNG.
    Image {
        png_base64: String,
    },
}

/// Holds no stack traces and no paths outside the project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Error)]
#[error("{code}: {message}")]
pub struct ToolError {
    pub code: String,
    pub message: String,
    #[serde(default)]
    pub details: Value,
}

/// Runs tool calls, either in this process or in the attached app.
pub trait ToolDispatcher: Send + Sync {
    /// `cancel` ends a script and takes back what it did. A single change is always finished.
    fn dispatch_cancellable(&self, tool: &str, arguments: Value, cancel: &CancelFlag) -> Result<ToolOutput, ToolError>;

    fn dispatch(&self, tool: &str, arguments: Value) -> Result<ToolOutput, ToolError> {
        self.dispatch_cancellable(tool, arguments, &CancelFlag::default())
    }
}
