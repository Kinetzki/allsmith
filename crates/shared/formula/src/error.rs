use thiserror::Error;

use crate::{MAX_CHARS, MAX_NAME_CHARS};

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{problem} (character {})", at + 1)]
pub struct FormulaError {
    /// Counted in characters, from 0.
    pub at: usize,
    pub problem: Problem,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum Problem {
    #[error("the formula is empty")]
    Empty,
    #[error("a formula can have at most {MAX_CHARS} characters")]
    TooLong,
    #[error("the formula is nested too deeply")]
    TooDeep,
    #[error("the formula ends too early")]
    Unfinished,
    #[error("a parenthesis is not closed")]
    Unclosed,
    #[error("`{0}` is not expected here")]
    Unexpected(String),
    #[error("`{0}` is no unit; use mm, cm, m, in, mil or deg, or put a sign such as * in front of it")]
    NoUnit(String),
    #[error("there is no number called `{0}`")]
    UnknownNumber(String),
    #[error("there is no function called `{0}`")]
    UnknownFunction(String),
    #[error("`{0}` takes one number")]
    TakesOne(String),
    #[error("the formula divides by zero")]
    DivisionByZero,
    #[error("the result is not a number, or too large")]
    NoResult,
}

impl Problem {
    pub(crate) fn at(self, at: usize) -> FormulaError {
        FormulaError { at, problem: self }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum NameError {
    #[error("must begin with a letter, followed by letters, digits and _")]
    NotAName,
    #[error("must be at most {MAX_NAME_CHARS} characters")]
    TooLong,
    #[error("is a unit or a function in formulas")]
    Reserved,
}
