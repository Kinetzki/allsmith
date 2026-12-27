//! What did not get through, and why.

use std::fmt;

use thiserror::Error;

use crate::statement::Statement;

/// Of a statement, or a piece of one, in a message.
const MAX_STATEMENT: usize = 120;
const MAX_REASON: usize = 300;

#[derive(Debug, Clone, PartialEq, Error)]
pub struct Refused {
    /// None when it is about a statement outside every model, or about the whole file.
    pub model: Option<String>,
    /// Counted from 1. None when it is about the whole file.
    pub line: Option<usize>,
    pub statement: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LeftOut {
    /// Counted from 1.
    pub line: usize,
    pub statement: String,
}

impl Refused {
    pub(crate) fn at(model: Option<&str>, statement: &Statement, reason: &str) -> Self {
        Self {
            model: model.map(str::to_owned),
            line: Some(statement.line),
            statement: shown(&statement.text, MAX_STATEMENT),
            reason: readable(reason),
        }
    }

    pub(crate) fn whole(reason: &str) -> Self {
        Self { model: None, line: None, statement: String::new(), reason: readable(reason) }
    }
}

impl LeftOut {
    pub(crate) fn of(line: usize, statement: &str) -> Self {
        Self { line, statement: shown(statement, MAX_STATEMENT) }
    }
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match (&self.model, self.line) {
            (Some(model), _) => write!(f, "{model} cannot be used: ")?,
            (None, Some(_)) => {}
            (None, None) => f.write_str("the file cannot be used: ")?,
        }
        if let Some(line) = self.line {
            write!(f, "line {line}, `{}`: ", self.statement)?;
        }
        f.write_str(&self.reason)
    }
}

/// With the quotes from the file cut short.
fn readable(reason: &str) -> String {
    let pieces: Vec<String> = reason.split('`').map(|piece| shown(piece, MAX_STATEMENT)).collect();
    shown(&pieces.join("`"), MAX_REASON)
}

/// A piece of the file, not too long and without signs that nobody sees or that turn the text around them.
fn shown(text: &str, most: usize) -> String {
    let is_visible =
        |sign: char| if sign.is_ascii() { !sign.is_ascii_control() } else { sign.escape_debug().count() == 1 };
    let mut signs = text.chars().map(|sign| if is_visible(sign) { sign } else { ' ' });
    let mut shown: String = signs.by_ref().take(most).collect();
    if signs.next().is_some() {
        shown.push('…');
    }
    shown
}
