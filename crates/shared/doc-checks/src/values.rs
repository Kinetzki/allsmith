//! Checks on single values, and the field paths that errors report.

use std::collections::BTreeSet;

use crate::{DocError, Identified};

pub const MAX_NAME_CHARS: usize = 200;
/// Title block fields, thread callouts and the like.
pub const MAX_TEXT_CHARS: usize = 1000;

pub type Check = Result<(), DocError>;

pub fn invalid(field: impl Into<String>, reason: impl Into<String>) -> DocError {
    DocError::InvalidArgs { field: field.into(), reason: reason.into() }
}

pub fn ensure(holds: bool, field: &str, reason: &str) -> Check {
    if holds { Ok(()) } else { Err(invalid(field, reason)) }
}

/// Puts the enclosing field in front of the one an error names.
pub trait Within {
    fn within(self, field: &str) -> Self;
    fn within_item(self, list: &str, index: usize) -> Self;
}

impl<T> Within for Result<T, DocError> {
    fn within(self, field: &str) -> Self {
        self.map_err(|error| nested(field, error))
    }

    fn within_item(self, list: &str, index: usize) -> Self {
        self.map_err(|error| nested(&format!("{list}[{index}]"), error))
    }
}

fn nested(outer: &str, error: DocError) -> DocError {
    match error {
        DocError::InvalidArgs { field, reason } => invalid(format!("{outer}.{field}"), reason),
        DocError::SetupInvalid { field, reason } => {
            DocError::SetupInvalid { field: format!("{outer}.{field}"), reason }
        }
        other => other,
    }
}

pub fn name(field: &str, value: &str) -> Check {
    ensure(!value.trim().is_empty(), field, "must not be empty")?;
    optional_name(field, value)
}

pub fn optional_name(field: &str, value: &str) -> Check {
    if value.chars().count() > MAX_NAME_CHARS {
        return Err(invalid(field, format!("must be at most {MAX_NAME_CHARS} characters")));
    }
    ensure(!value.chars().any(char::is_control), field, "must not contain control characters")
}

pub fn text(field: &str, value: &str) -> Check {
    if value.chars().count() > MAX_TEXT_CHARS {
        return Err(invalid(field, format!("must be at most {MAX_TEXT_CHARS} characters")));
    }
    Ok(())
}

pub fn unique_ids<T: Identified>(list: &str, items: &[T]) -> Check {
    let mut seen = BTreeSet::new();
    for (index, item) in items.iter().enumerate() {
        if !seen.insert(item.id()) {
            return Err(invalid(format!("{list}[{index}].id"), format!("repeats the {} id {}", T::WHAT, item.id())));
        }
    }
    Ok(())
}

pub fn unused_id<T: Identified>(field: &str, items: &[T], id: T::Id) -> Check {
    if items.iter().any(|item| item.id() == id) {
        return Err(invalid(field, format!("the {} id {id} is already in use", T::WHAT)));
    }
    Ok(())
}
