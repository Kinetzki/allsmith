//! Names every place where two values are not the same.

use serde_json::Value;

/// More would hide the first ones, which usually explain the rest.
const SHOWN: usize = 20;
/// KiCad keeps these seen from the board and in whole nanometres, so that they are rounded when they are turned. In mm.
const ROUNDED: &str = ".keepouts";
const ROUNDING: f64 = 2.1e-6;

#[track_caller]
pub fn assert_alike(what: &str, ours: &Value, back: &Value) {
    let mut found = Vec::new();
    compare("", ours, back, &mut found);
    let shown = found.iter().take(SHOWN).map(String::as_str).collect::<Vec<_>>().join("\n  ");
    assert!(found.is_empty(), "{what} comes back with {} differences:\n  {shown}", found.len());
}

fn compare(path: &str, ours: &Value, back: &Value, found: &mut Vec<String>) {
    match (ours, back) {
        (Value::Object(ours), Value::Object(back)) if ours.keys().eq(back.keys()) => {
            for (key, value) in ours {
                compare(&format!("{path}.{key}"), value, &back[key], found);
            }
        }
        (Value::Array(ours), Value::Array(back)) if ours.len() == back.len() => {
            for (index, (ours, back)) in ours.iter().zip(back).enumerate() {
                compare(&format!("{path}[{index}]"), ours, back, found);
            }
        }
        (Value::Number(a), Value::Number(b)) if path.contains(ROUNDED) => {
            if a.as_f64().zip(b.as_f64()).is_none_or(|(a, b)| (a - b).abs() > ROUNDING) {
                found.push(format!("{path}: {ours} became {back}"));
            }
        }
        _ if ours == back => {}
        _ => found.push(format!("{path}: {ours} became {back}")),
    }
}
