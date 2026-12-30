use std::collections::BTreeSet;

use crate::{
    FormulaError, MAX_NAME_CHARS, NameError,
    functions::{constant, function, unit},
    tokens::{Kind, Token, continues_name, starts_name, tokens},
};

/// Whether a number of the project can be called that.
pub fn check_name(name: &str) -> Result<(), NameError> {
    if !name.starts_with(starts_name) || !name.chars().all(continues_name) {
        return Err(NameError::NotAName);
    }
    if name.chars().count() > MAX_NAME_CHARS {
        return Err(NameError::TooLong);
    }
    let is_known = function(name).is_some() || unit(name).is_some() || constant(name).is_some();
    if is_known { Err(NameError::Reserved) } else { Ok(()) }
}

/// The numbers of the project that a formula uses.
pub fn names(formula: &str) -> Result<BTreeSet<&str>, FormulaError> {
    Ok(used(&tokens(formula)?).map(|(name, _)| name).collect())
}

/// The same text with one number called something else.
pub fn renamed(formula: &str, from: &str, to: &str) -> Result<String, FormulaError> {
    let (mut text, mut done) = (String::with_capacity(formula.len()), 0);
    for (_, token) in used(&tokens(formula)?).filter(|(name, _)| *name == from) {
        text.push_str(&formula[done..token.bytes.start]);
        text.push_str(to);
        done = token.bytes.end;
    }
    text.push_str(&formula[done..]);
    Ok(text)
}

fn used<'a, 't>(tokens: &'a [Token<'t>]) -> impl Iterator<Item = (&'t str, &'a Token<'t>)> {
    tokens.iter().filter_map(|token| match token.kind {
        Kind::Name(name) if check_name(name) != Err(NameError::Reserved) => Some((name, token)),
        _ => None,
    })
}
