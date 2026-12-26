//! Tool definitions and results in the form MCP wants.

use allsmith_agent_tools::{ToolDefinition, ToolError, ToolOutput};
use rmcp::model::{CallToolResult, ContentBlock, Tool, ToolAnnotations};
use serde_json::{Map, Value, json};

pub fn tool(definition: ToolDefinition) -> Tool {
    let ToolDefinition { name, description, input_schema, read_only, additive } = definition;
    let schema = match input_schema {
        Value::Object(schema) => schema,
        _ => Map::new(),
    };
    // To MCP every change is destructive that does more than add something, even one that can be undone.
    let hints = ToolAnnotations::new().read_only(read_only).destructive(!read_only && !additive).open_world(false);
    Tool::new(name, description, schema).with_annotations(hints)
}

pub fn result(outcome: Result<ToolOutput, ToolError>) -> CallToolResult {
    match outcome {
        Ok(ToolOutput::Json { value }) => CallToolResult::success(vec![ContentBlock::text(value.to_string())]),
        Ok(ToolOutput::Image { png_base64 }) => {
            CallToolResult::success(vec![ContentBlock::image(png_base64, "image/png")])
        }
        Err(ToolError { code, message, details }) => {
            CallToolResult::structured_error(json!({ "code": code, "message": message, "details": details }))
        }
    }
}
