//! What crosses the pipe. The client speaks first, and every message but `Cancel` gets one reply.

use allsmith_agent_tools::{ToolError, ToolOutput};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Raised whenever these messages change, because the app and `cad-mcp` can be updated apart.
pub const VERSION: u32 = 2;

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMessage {
    Hello {
        version: u32,
    },
    Call {
        tool: String,
        arguments: Value,
    },
    /// Ends the running call early, which is still answered. Means nothing when no call runs.
    Cancel,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMessage {
    Welcome,
    WrongVersion { supported: u32 },
    Reply { result: Result<ToolOutput, ToolError> },
}
