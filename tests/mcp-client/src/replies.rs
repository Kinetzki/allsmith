use serde_json::{Value, json};

/// What a client says about itself first.
pub fn hello() -> Value {
    json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "test", "version": "1" } })
}

/// The value a tool returned, or its error as `{code, message, details}`.
pub fn outcome(answer: &Value) -> Result<Value, Value> {
    let result = &answer["result"];
    let text = result["content"][0]["text"].as_str().unwrap_or_else(|| panic!("no text in {answer}"));
    let value = serde_json::from_str(text).unwrap();
    if result["isError"] == true { Err(value) } else { Ok(value) }
}
