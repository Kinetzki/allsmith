//! Names filled in for things the caller left unnamed.

use std::collections::HashSet;

use crate::limits::MAX_NAME_CHARS;

/// `text` as a valid name, for text that was not typed as one. `None` when nothing is left.
pub fn name_from(text: &str) -> Option<String> {
    let name: String = text.chars().filter(|c| !c.is_control()).take(MAX_NAME_CHARS).collect();
    Some(name.trim().to_owned()).filter(|name| !name.is_empty())
}

/// `label` with the lowest number that no existing name uses, such as `Extrude 2`.
pub(crate) fn next_name<'a>(label: &str, existing: impl Iterator<Item = &'a str>) -> String {
    let used: HashSet<&str> = existing.collect();
    let mut number = 1;
    loop {
        let name = numbered(label, number);
        if !used.contains(name.as_str()) {
            return name;
        }
        number += 1;
    }
}

/// Instances are named after their part, whose name may already be as long as names can be.
fn numbered(label: &str, number: usize) -> String {
    let number = format!(" {number}");
    let label: String = label.chars().take(MAX_NAME_CHARS - number.len()).collect();
    label.trim_end().to_owned() + &number
}

/// Keeps a given name, trimmed, or makes one.
pub(crate) fn name_or_next<'a>(given: &str, label: &str, existing: impl Iterator<Item = &'a str>) -> String {
    match given.trim() {
        "" => next_name(label, existing),
        given => given.to_owned(),
    }
}
