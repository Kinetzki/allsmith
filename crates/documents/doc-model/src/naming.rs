//! Names filled in for things the caller left unnamed.

use std::collections::HashSet;

use crate::limits::MAX_NAME_CHARS;

/// `text` as a valid name, for text that was not typed as one. `None` when nothing is left.
pub fn name_from(text: &str) -> Option<String> {
    let name: String = text.chars().filter(|c| !c.is_control()).take(MAX_NAME_CHARS).collect();
    Some(name.trim().to_owned()).filter(|name| !name.is_empty())
}

/// `Screw` for `Screw 3`. A name that does not end in a number is returned as it is.
pub fn without_number(name: &str) -> &str {
    let is_number = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    name.rsplit_once(' ').filter(|(_, number)| is_number(number)).map_or(name, |(label, _)| label)
}

/// `label` with the lowest number that no existing name uses, such as `Extrude 2`.
pub fn next_name<'a>(label: &str, existing: impl Iterator<Item = &'a str>) -> String {
    first_unused(existing, |number| with_ending(label, &format!(" {number}")))
}

/// Such as `Lid copy`, then `Lid copy 2`, also for a copy of a copy.
pub(crate) fn name_of_copy<'a>(name: &str, existing: impl Iterator<Item = &'a str>) -> String {
    let is_number = |text: &str| text.strip_prefix(' ').is_some_and(|number| number.parse::<usize>().is_ok());
    let original = match name.rsplit_once(" copy") {
        Some((original, rest)) if rest.is_empty() || is_number(rest) => original,
        _ => name,
    };
    first_unused(existing, |number| match number {
        1 => with_ending(original, " copy"),
        _ => with_ending(original, &format!(" copy {number}")),
    })
}

fn first_unused<'a>(existing: impl Iterator<Item = &'a str>, name: impl Fn(usize) -> String) -> String {
    let used: HashSet<&str> = existing.collect();
    let mut number = 1;
    loop {
        let name = name(number);
        if !used.contains(name.as_str()) {
            return name;
        }
        number += 1;
    }
}

/// Copies and instances are named after their part, whose name may already be as long as names can be.
fn with_ending(name: &str, ending: &str) -> String {
    let name: String = name.chars().take(MAX_NAME_CHARS - ending.len()).collect();
    name.trim_end().to_owned() + ending
}

/// Keeps a given name, trimmed, or makes one.
pub(crate) fn name_or_next<'a>(given: &str, label: &str, existing: impl Iterator<Item = &'a str>) -> String {
    match given.trim() {
        "" => next_name(label, existing),
        given => given.to_owned(),
    }
}
