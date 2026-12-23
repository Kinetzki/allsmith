//! JSON Schemas for the tool arguments, taken from the Rust types and trimmed for agents.

use std::collections::BTreeSet;

use schemars::{JsonSchema, generate::SchemaSettings};
use serde_json::{Value, json};
use uuid::Uuid;

pub fn of<A: JsonSchema>() -> Value {
    let settings = SchemaSettings::draft2020_12().with(|settings| settings.meta_schema = None);
    let mut schema = settings.into_generator().into_root_schema_for::<A>().to_value();
    tidy(&mut schema);
    if let Value::Object(root) = &mut schema {
        root.entry("properties").or_insert_with(|| json!({}));
    }
    schema
}

/// Drops what tells an agent nothing. A property may have the name of a keyword, but then its value
/// is a schema and not a text. Generated ids appear as a random default, which would also
/// make the schema differ from run to run.
fn tidy(schema: &mut Value) {
    match schema {
        Value::Object(fields) => {
            if fields.get("title").is_some_and(Value::is_string) {
                fields.remove("title");
            }
            if fields.get("format").and_then(Value::as_str).is_some_and(|format| format != "uuid") {
                fields.remove("format");
            }
            if fields.get("default").and_then(Value::as_str).is_some_and(|text| Uuid::parse_str(text).is_ok()) {
                fields.remove("default");
            }
            fields.values_mut().for_each(tidy);
        }
        Value::Array(items) => items.iter_mut().for_each(tidy),
        _ => {}
    }
}

/// Says where labels work, by the same rules as `labels::resolve`.
pub fn allow_labels(schema: &mut Value, links: &[&str]) {
    match schema {
        Value::Object(fields) => {
            if let Some(Value::Object(properties)) = fields.get_mut("properties") {
                let names_something_else = properties.contains_key("type");
                for (name, property) in properties {
                    let help = match name.as_str() {
                        "id" if !names_something_else => {
                            "A label of your own, or leave it out. To edit something: its UUID or label."
                        }
                        name if links.contains(&name) => "UUID or label.",
                        _ => continue,
                    };
                    if let Value::Object(property) = property
                        && property.remove("format").is_some()
                    {
                        property.insert("description".to_owned(), json!(help));
                    }
                }
            }
            fields.values_mut().for_each(|value| allow_labels(value, links));
        }
        Value::Array(items) => items.iter_mut().for_each(|item| allow_labels(item, links)),
        _ => {}
    }
}

/// Removes choices of a tagged type, and the definitions that only they used.
pub fn remove_variants(schema: &mut Value, tagged_type: &str, tags: &[&str]) {
    let is_removed = |variant: &Value| {
        let tag = variant.pointer("/properties/type/const").and_then(Value::as_str);
        tag.is_some_and(|tag| tags.contains(&tag))
    };
    if let Some(Value::Array(variants)) = schema.pointer_mut(&format!("/$defs/{tagged_type}/oneOf")) {
        variants.retain(|variant| !is_removed(variant));
    }
    drop_unused_definitions(schema);
}

fn drop_unused_definitions(schema: &mut Value) {
    loop {
        let mut used = BTreeSet::new();
        collect_references(schema, &mut used);
        let Some(Value::Object(definitions)) = schema.get_mut("$defs") else { return };
        let before = definitions.len();
        definitions.retain(|name, _| used.contains(name));
        if definitions.len() == before {
            return;
        }
    }
}

fn collect_references(schema: &Value, used: &mut BTreeSet<String>) {
    match schema {
        Value::Object(fields) => {
            if let Some(name) =
                fields.get("$ref").and_then(Value::as_str).and_then(|path| path.strip_prefix("#/$defs/"))
            {
                used.insert(name.to_owned());
            }
            fields.values().for_each(|value| collect_references(value, used));
        }
        Value::Array(items) => items.iter().for_each(|item| collect_references(item, used)),
        _ => {}
    }
}
