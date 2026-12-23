//! Lets an agent write short labels such as `corner` where the documents use UUIDs.
//!
//! Without them, an agent would have to invent a UUID for every sketch point before it could
//! draw a line between two of them.

use std::{cmp::Reverse, collections::BTreeMap};

use serde_json::{Map, Value};
use uuid::Uuid;

use crate::{errors, tool::Outcome};

const MAX_LABEL_CHARS: usize = 64;
const SHOWN_LABELS: usize = 8;

/// The new id behind each label, for the reply.
pub type Labels = BTreeMap<String, Uuid>;

/// Gives every labelled new item an id, and replaces the labels in the fields named `links`.
///
/// Items are the objects with an `id` and no `type`. References such as `{"type": "part", "id": ..}`
/// have both and always name something that exists already. So does the item in an edit whose type
/// begins with `edit_`.
pub fn resolve(arguments: &mut Value, links: &[&str]) -> Outcome<Labels> {
    let mut labels = Labels::new();
    define(arguments, &mut labels)?;
    link(arguments, links, &labels)?;
    Ok(labels)
}

fn define(value: &mut Value, labels: &mut Labels) -> Outcome<()> {
    match value {
        Value::Object(fields) if is_replacement(fields) => Ok(()),
        Value::Object(fields) => {
            if !fields.contains_key("type")
                && let Some(Value::String(id)) = fields.get_mut("id")
                && Uuid::parse_str(id).is_err()
            {
                check_label(id)?;
                let new = Uuid::new_v4();
                if labels.insert(id.clone(), new).is_some() {
                    return Err(errors::invalid(format!("the label `{id}` is used for two items")));
                }
                *id = new.to_string();
            }
            fields.values_mut().try_for_each(|value| define(value, labels))
        }
        Value::Array(items) => items.iter_mut().try_for_each(|item| define(item, labels)),
        _ => Ok(()),
    }
}

fn link(value: &mut Value, links: &[&str], labels: &Labels) -> Outcome<()> {
    match value {
        Value::Object(fields) => {
            let is_replacement = is_replacement(fields);
            fields.iter_mut().try_for_each(|(name, value)| match value {
                Value::String(text) if links.contains(&name.as_str()) => to_id(name, text, labels),
                Value::Object(item) if is_replacement => {
                    match item.get_mut("id") {
                        Some(Value::String(id)) => to_id("id", id, labels)?,
                        Some(_) => {}
                        None => return Err(errors::invalid(format!("{name}.id: is missing, it says what to replace"))),
                    }
                    link(value, links, labels)
                }
                value => link(value, links, labels),
            })
        }
        Value::Array(items) => items.iter_mut().try_for_each(|item| link(item, links, labels)),
        _ => Ok(()),
    }
}

fn is_replacement(fields: &Map<String, Value>) -> bool {
    fields.get("type").and_then(Value::as_str).is_some_and(|kind| kind.starts_with("edit_"))
}

fn to_id(field: &str, text: &mut String, labels: &Labels) -> Outcome<()> {
    if let Some(id) = labels.get(text) {
        *text = id.to_string();
    } else if Uuid::parse_str(text).is_err() {
        let known = similar_first(text, labels);
        return Err(errors::invalid(format!(
            "{field}: `{text}` is neither a UUID nor the label of an item in this call{known}"
        )));
    }
    Ok(())
}

fn similar_first(wanted: &str, labels: &Labels) -> String {
    if labels.is_empty() {
        return String::new();
    }
    let mut known: Vec<&str> = labels.keys().map(String::as_str).collect();
    known.sort_by_key(|label| Reverse(label.chars().zip(wanted.chars()).take_while(|(a, b)| a == b).count()));
    let hidden = known.len().saturating_sub(SHOWN_LABELS);
    known.truncate(SHOWN_LABELS);
    let more = if hidden > 0 { format!(" and {hidden} more") } else { String::new() };
    format!(", which has {}{more}", known.join(", "))
}

pub fn check_label(label: &str) -> Outcome<()> {
    let is_allowed = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.');
    if label.is_empty() || label.chars().count() > MAX_LABEL_CHARS || !label.chars().all(is_allowed) {
        return Err(errors::invalid(format!(
            "an id must be a UUID or a label of up to {MAX_LABEL_CHARS} letters, digits, `_`, `-` and `.`"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn labels_become_ids_wherever_they_are_used() {
        let known = Uuid::new_v4().to_string();
        let mut arguments = json!({
            "part": "not touched",
            "model": { "type": "part", "id": "not touched" },
            "entities": [
                { "id": "a", "geometry": { "type": "point", "at": [0, 0] } },
                { "id": known, "geometry": { "type": "point", "at": [1, 0] } },
                { "id": "edge", "geometry": { "type": "line", "start": "a", "end": known } },
            ],
        });
        let labels = resolve(&mut arguments, &["start", "end"]).unwrap();
        assert_eq!(labels.keys().collect::<Vec<_>>(), ["a", "edge"]);
        assert_eq!(arguments["entities"][0]["id"], json!(labels["a"]));
        assert_eq!(arguments["entities"][2]["geometry"]["start"], json!(labels["a"]));
        assert_eq!(arguments["entities"][2]["geometry"]["end"], json!(known));
        assert_eq!((&arguments["part"], &arguments["model"]["id"]), (&json!("not touched"), &json!("not touched")));
    }

    #[test]
    fn an_edit_can_replace_an_item_from_the_same_call() {
        let mut edits = json!([
            { "type": "add_view", "view": { "id": "front" } },
            { "type": "edit_view", "view": { "id": "front", "kind": { "parent": "front" } } },
        ]);
        let labels = resolve(&mut edits, &["view", "parent"]).unwrap();
        let front = json!(labels["front"]);
        assert_eq!((labels.len(), &edits[0]["view"]["id"], &edits[1]["view"]["id"]), (1, &front, &front));
        assert_eq!(edits[1]["view"]["kind"]["parent"], front);
    }

    #[test]
    fn a_wrong_label_is_answered_with_the_ones_that_exist() {
        let hint = |count: usize, wanted: &str| {
            let mut items: Vec<_> = (0..count).map(|index| json!({ "id": format!("corner_{index}") })).collect();
            items.push(json!({ "id": "plate.left" }));
            items.push(json!({ "start": wanted }));
            resolve(&mut json!(items), &["start"]).unwrap_err().message
        };
        assert!(
            hint(2, "plate.lft").ends_with(", which has plate.left, corner_0, corner_1"),
            "{}",
            hint(2, "plate.lft")
        );
        assert!(hint(20, "corner").contains("which has corner_0, corner_1,"));
        assert!(hint(20, "corner").ends_with(" and 13 more"), "{}", hint(20, "corner"));
        let alone = resolve(&mut json!({ "start": "a" }), &["start"]).unwrap_err().message;
        assert!(alone.ends_with("the label of an item in this call"), "{alone}");
    }

    #[test]
    fn t_tools_02_labels_that_mean_nothing_are_refused() {
        let point = |id: &str| json!({ "id": id });
        for (arguments, expected) in [
            (json!([point("a"), point("a")]), "used for two items"),
            (json!([point("a"), { "start": "b" }]), "start: `b` is neither"),
            (json!([point("a"), { "type": "edit_view", "view": { "name": "b" } }]), "view.id: is missing"),
            (json!([point("a"), { "type": "edit_view", "view": { "id": "b" } }]), "id: `b` is neither"),
            (json!([point("two words")]), "letters, digits"),
            (json!([point("")]), "letters, digits"),
            (json!([point(&"x".repeat(65))]), "letters, digits"),
        ] {
            let error = resolve(&mut arguments.clone(), &["start"]).unwrap_err();
            assert_eq!(error.code, "INVALID_ARGS");
            assert!(error.message.contains(expected), "{} does not contain {expected}", error.message);
        }
    }
}
