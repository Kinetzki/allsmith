//! Checks and parses the arguments an agent sends. Nothing here trusts their size or shape.

use serde::{Deserialize, Deserializer};
use std::collections::HashSet;

use serde_json::{Value, json};

use crate::{ToolError, errors, tool::Arguments};

/// Names of faces and edges are the longest strings a tool needs.
const MAX_TEXT_BYTES: usize = 4096;
const MAX_ITEMS: usize = 10_000;
const MAX_VALUES: usize = 200_000;

/// The one field that may be longer. Its own tool checks its size.
pub const CODE_FIELD: &str = "code";

/// Tells a field that is null from one that is left out, which stays `None`.
pub fn or_null<'de, D: Deserializer<'de>, T: Deserialize<'de>>(deserializer: D) -> Result<Option<Option<T>>, D::Error> {
    Option::deserialize(deserializer).map(Some)
}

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
    let mut dropped = Vec::new();
    find_dropped(&arguments, &used, "", "", &mut dropped);
    let mut checked = HashSet::new();
    for Dropped { place, field } in dropped {
        if checked.insert(field) && is_ignored::<A>(&arguments, &place) {
            return Err(errors::invalid(format!("unknown field `{}`", readable(&place))));
        }
    }
    Ok(parsed)
}

/// A field that is gone when the parsed arguments are written out again. Serde ignores unknown ones next to a tag that
/// takes none, such as `{"type": "x", "offset": 1}`. Known ones are left out when they say what holds without them.
struct Dropped {
    /// As a JSON pointer.
    place: String,
    /// The names and types on the way to it, which are the same for every item of a list.
    field: String,
}

fn find_dropped(given: &Value, used: &Value, place: &str, field: &str, found: &mut Vec<Dropped>) {
    match (given, used) {
        (Value::Object(given), Value::Object(used)) => {
            let kind = given.get("type").and_then(Value::as_str).unwrap_or_default();
            for (name, value) in given {
                let place = format!("{place}/{}", name.replace('~', "~0").replace('/', "~1"));
                let field = format!("{field} {kind}/{name}");
                match used.get(name) {
                    Some(used) => find_dropped(value, used, &place, &field, found),
                    None => found.push(Dropped { place, field }),
                }
            }
        }
        (Value::Array(given), Value::Array(used)) => {
            for (index, (given, used)) in given.iter().zip(used).enumerate() {
                find_dropped(given, used, &format!("{place}/{index}"), field, found);
            }
        }
        _ => {}
    }
}

/// Tries it out: a field that is read does not take just anything.
fn is_ignored<A: Arguments>(arguments: &Value, place: &str) -> bool {
    let mut changed = arguments.clone();
    if let Some(value) = changed.pointer_mut(place) {
        *value = json!({ "": [] });
    }
    A::deserialize(&changed).is_ok()
}

/// Like `operations[0].target`.
fn readable(place: &str) -> String {
    let path = place.split('/').skip(1).fold(String::new(), |path, step| match step.parse::<usize>() {
        Ok(index) => format!("{path}[{index}]"),
        Err(_) if path.is_empty() => step.to_owned(),
        Err(_) => format!("{path}.{step}"),
    });
    path.replace("~1", "/").replace("~0", "~")
}

#[cfg(test)]
mod tests {
    use allsmith_doc_model::{AxisRef, BodyOperation, PlaneRef};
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
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        planes: Vec<PlaneRef>,
    }

    #[test]
    fn t_tools_02_every_problem_names_the_field() {
        let cases = [
            (json!({}), "missing field `axis`"),
            (json!({ "axis": { "type": "x" }, "speed": 1 }), "unknown field `speed`, expected one of `axis`"),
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
    fn t_tools_102_a_field_that_says_what_holds_anyway_is_known() {
        let on_face =
            |offset: f64| json!({ "type": "face", "face": { "kind": "face", "name": "a" }, "offset": offset });
        let probe = |axis: Value, planes: Value| parse::<Probe>(json!({ "axis": axis, "planes": planes }));
        assert_eq!(probe(json!({ "type": "x" }), json!([])).unwrap().planes, []);
        let planes = json!([on_face(0.0), on_face(2.0), on_face(0.0)]);
        assert_eq!(probe(json!({ "type": "x" }), planes.clone()).unwrap().planes.len(), 3);
        let error = probe(json!({ "type": "x", "a/b": 0 }), planes).unwrap_err();
        assert!(error.message.contains("unknown field `axis.a/b`"), "{error}");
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
