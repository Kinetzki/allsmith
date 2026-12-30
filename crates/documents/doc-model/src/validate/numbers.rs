//! Checks on named numbers.

use std::collections::BTreeSet;

use super::values::{Check, Within, ensure, invalid, text};
use crate::{DocError, NamedNumber, limits::MAX_NUMBERS};

/// Names may not differ in capital letters only (A701).
pub(crate) fn free_name<'n>(field: &str, name: &str, others: impl IntoIterator<Item = &'n NamedNumber>) -> Check {
    is_name(field, name)?;
    let wanted = name.to_lowercase();
    match others.into_iter().find(|other| other.name.to_lowercase() == wanted) {
        Some(taken) => Err(invalid(field, format!("there is already a number called {}", taken.name))),
        None => Ok(()),
    }
}

fn is_name(field: &str, name: &str) -> Check {
    allsmith_formula::check_name(name).map_err(|error| invalid(field, error.to_string()))
}

/// The numbers of a file. Their formulas are checked when they are worked out.
pub(crate) fn numbers(numbers: &[NamedNumber]) -> Check {
    if numbers.len() > MAX_NUMBERS {
        return Err(DocError::LimitReached { what: "numbers", limit: MAX_NUMBERS });
    }
    let mut taken = BTreeSet::new();
    let mut check = |number: &NamedNumber| {
        is_name("name", &number.name)?;
        ensure(taken.insert(number.name.to_lowercase()), "name", "belongs to another number too")?;
        text("note", &number.note)
    };
    numbers.iter().enumerate().try_for_each(|(index, number)| check(number).within_item("numbers", index))
}
