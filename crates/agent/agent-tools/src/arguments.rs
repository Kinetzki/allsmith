//! Checks and parses the arguments an agent sends. Nothing here trusts their size or shape.

use serde_json::Value;

use crate::{ToolError, errors, tool::Arguments};

/// Names of faces and edges are the longest strings a tool needs.
const MAX_TEXT_BYTES: usize = 4096;
const MAX_ITEMS: usize = 10_000;
const MAX_VALUES: usize = 200_000;

/// The one field that may be longer. Its own tool checks its size.
pub const CODE_FIELD: &str = "code";

/// Refuses oversized input before any work is done with it.
pub fn check_size(arguments: &Value) -> Result<(), ToolError> {
    let Value::Object(fields) = arguments else {
        return Err(errors::invalid("the arguments must be a JSON object"));
    };
    let mut values = 0;
    for (name, value) in fields {
        if name != CODE_FIELD || !value.is_string() {
            check_value(value, name, &mut values)?;
        }
    }
    Ok(())
}

fn check_value(value: &Value, field: &str, values: &mut usize) -> Result<(), ToolError> {
    *values += 1;
    if *values > MAX_VALUES {
        return Err(errors::invalid(format!("the arguments hold more than {MAX_VALUES} values")));
    }
    let fits = match value {
        Value::String(text) => text.len() <= MAX_TEXT_BYTES,
        Value::Array(items) => items.len() <= MAX_ITEMS,
        Value::Object(fields) => fields.keys().all(|name| name.len() <= MAX_TEXT_BYTES),
        _ => true,
    };
    if !fits {
        return Err(errors::invalid(format!(
            "{field} is too long, the limits are {MAX_TEXT_BYTES} bytes of text and {MAX_ITEMS} list items"
        )));
    }
    match value {
        Value::Array(items) => items.iter().try_for_each(|item| check_value(item, field, values)),
        Value::Object(fields) => fields.iter().try_for_each(|(name, value)| check_value(value, name, values)),
        _ => Ok(()),
    }
}

pub fn parse<A: Arguments>(arguments: Value) -> Result<A, ToolError> {
    let parsed: A = serde_path_to_error::deserialize(&arguments).map_err(|error| {
        let path = error.path().to_string();
        let reason = error.into_inner();
        match path.as_str() {
            "." => errors::invalid(reason.to_string()),
            path => errors::invalid(format!("{path}: {reason}")),
        }
    })?;
    let used = serde_json::to_value(&parsed).map_err(errors::internal)?;
    match unused_field(&arguments, &used, "") {
        Some(path) => Err(errors::invalid(format!("unknown field `{path}`"))),
        None => Ok(parsed),
    }
}

/// Serde drops extra fields next to a tag that takes none, such as `{"type": "x", "offset": 1}`.
/// The parsed arguments written out again show which ones were dropped.
fn unused_field(given: &Value, used: &Value, path: &str) -> Option<String> {
    match (given, used) {
        (Value::Object(given), Value::Object(used)) => given.iter().find_map(|(name, value)| {
            let path = if path.is_empty() { name.clone() } else { format!("{path}.{name}") };
            match used.get(name) {
                Some(used) => unused_field(value, used, &path),
                None => Some(path),
            }
        }),
        (Value::Array(given), Value::Array(used)) => given
            .iter()
            .zip(used)
            .enumerate()
            .find_map(|(index, (given, used))| unused_field(given, used, &format!("{path}[{index}]"))),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use allsmith_doc_model::{AxisRef, BodyOperation};
    use schemars::JsonSchema;
    use serde::{Deserialize, Serialize};
    use serde_json::json;

    use super::*;

    #[derive(Debug, Serialize, Deserialize, JsonSchema)]
    #[serde(deny_unknown_fields)]
    struct Probe {
        axis: AxisRef,
        #[serde(default)]
        operations: Vec<BodyOperation>,
    }

    #[test]
    fn t_tools_02_every_problem_names_the_field() {
        let cases = [
            (json!({}), "missing field `axis`"),
            (json!({ "axis": { "type": "x" }, "speed": 1 }), "unknown field `speed`, expected `axis` or `operations`"),
            (json!({ "axis": { "type": "w" } }), "axis.type: unknown variant `w`"),
            (json!({ "axis": { "type": "x", "offset": 1 } }), "unknown field `axis.offset`"),
            (
                json!({ "axis": { "type": "x" }, "operations": [{ "type": "new_body", "target": null }] }),
                "unknown field `operations[0].target`",
            ),
        ];
        for (arguments, expected) in cases {
            let error = parse::<Probe>(arguments).unwrap_err();
            assert_eq!(error.code, "INVALID_ARGS");
            assert!(error.message.contains(expected), "{} does not contain {expected}", error.message);
        }
    }

    #[test]
    fn t_tools_02_oversized_arguments_are_refused() {
        let long = |length| "x".repeat(length);
        let nested = |outer, inner| vec![vec![0; inner]; outer];
        assert!(check_size(&json!({ "name": long(4096), "list": vec![0; 10_000] })).is_ok());
        assert!(check_size(&json!({ "code": long(300_000) })).is_ok());
        for (arguments, expected) in [
            (json!({ "name": long(4097) }), "name is too long"),
            (json!({ "list": vec![0; 10_001] }), "list is too long"),
            (json!({ "nested": { "code": long(4097) } }), "code is too long"),
            (json!({ "code": [long(4097)] }), "code is too long"),
            (json!({ "lists": nested(100, 2_000) }), "more than 200000 values"),
            (json!([1]), "must be a JSON object"),
        ] {
            let error = check_size(&arguments).unwrap_err();
            assert_eq!(error.code, "INVALID_ARGS");
            assert!(error.message.contains(expected), "{} does not contain {expected}", error.message);
        }
    }
}
