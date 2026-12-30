use std::ops::Range;

use crate::{FormulaError, MAX_CHARS, Problem};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Kind<'t> {
    Number(f64),
    Name(&'t str),
    Sign(char),
}

#[derive(Debug, Clone)]
pub(crate) struct Token<'t> {
    /// Counted in characters.
    pub at: usize,
    pub bytes: Range<usize>,
    pub kind: Kind<'t>,
}

pub(crate) fn starts_name(letter: char) -> bool {
    letter.is_alphabetic()
}

pub(crate) fn continues_name(letter: char) -> bool {
    letter.is_alphabetic() || letter.is_ascii_digit() || letter == '_'
}

pub(crate) fn tokens(text: &str) -> Result<Vec<Token<'_>>, FormulaError> {
    if text.chars().nth(MAX_CHARS).is_some() {
        return Err(Problem::TooLong.at(MAX_CHARS));
    }
    let mut found = Vec::new();
    let (mut at, mut rest) = (0, text);
    while let Some(letter) = rest.chars().next() {
        let start = text.len() - rest.len();
        let (length, kind) = match letter {
            _ if letter.is_whitespace() => (letter.len_utf8(), None),
            '0'..='9' | '.' => {
                let length = number_length(rest);
                let number = rest[..length].parse().map_err(|_| Problem::Unexpected(".".to_owned()).at(at))?;
                (length, Some(Kind::Number(number)))
            }
            _ if starts_name(letter) => {
                let length = rest.find(|letter| !continues_name(letter)).unwrap_or(rest.len());
                (length, Some(Kind::Name(&rest[..length])))
            }
            '+' | '-' | '*' | '/' | '^' | '(' | ')' | ',' => (1, Some(Kind::Sign(letter))),
            _ => return Err(Problem::Unexpected(letter.escape_debug().to_string()).at(at)),
        };
        found.extend(kind.map(|kind| Token { at, bytes: start..start + length, kind }));
        at += rest[..length].chars().count();
        rest = &rest[length..];
    }
    if found.is_empty() { Err(Problem::Empty.at(0)) } else { Ok(found) }
}

/// An `e` belongs to a number only with digits behind it, so `2e` is a number and a name.
fn number_length(text: &str) -> usize {
    let digits = |from: usize| from + text[from..].bytes().take_while(u8::is_ascii_digit).count();
    let mut end = digits(0);
    if text[end..].starts_with('.') {
        end = digits(end + 1);
    }
    if text[end..].starts_with(['e', 'E']) {
        let signed = text[end + 1..].starts_with(['+', '-']);
        let exponent = end + 1 + usize::from(signed);
        if digits(exponent) > exponent {
            end = digits(exponent);
        }
    }
    end
}
