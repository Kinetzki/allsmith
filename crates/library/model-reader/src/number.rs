//! Numbers of a file, written so that they cannot be taken for others.

const MAX_CHARS: usize = 100;

#[derive(Debug, Clone, PartialEq)]
pub struct Number {
    text: String,
    value: f64,
}

impl Number {
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn value(&self) -> f64 {
        self.value
    }

    /// The number that a text begins with, and its length there. Letters that say nothing about its size are left out,
    /// because the simulator takes `10A` for 10 atto.
    pub fn at_start(text: &str) -> Result<(Self, usize), String> {
        let is_digit = |sign: char| sign.is_ascii_digit();
        let whole = taken(text, is_digit);
        let mut length = whole.len();
        let mut part = "";
        if let Some(behind) = text[length..].strip_prefix('.') {
            part = taken(behind, is_digit);
            length += 1 + part.len();
        }
        let (power, power_length) = power(&text[length..]);
        length += power_length;
        let letters = taken(&text[length..], |sign| sign.is_ascii_alphabetic() || "µμΩ".contains(sign));
        length += letters.len();
        let goes_on = text[length..].starts_with(|sign: char| is_digit(sign) || sign == '_');
        // `1e` could be a power or a unit.
        let is_unclear = goes_on || letters.starts_with(['e', 'E']);
        if whole.is_empty() && part.is_empty() || is_unclear {
            return Err(format!("`{}` is not a number", taken(text, |sign| !sign.is_whitespace())));
        }
        let whole = whole.trim_start_matches('0');
        let point = if part.is_empty() { "" } else { "." };
        let digits = format!("{}{point}{part}", if whole.is_empty() { "0" } else { whole });
        let number = Self::new(&digits, power, letters);
        let is_usable = number.value.is_finite() && number.text.len() <= MAX_CHARS;
        if is_usable { Ok((number, length)) } else { Err("a number is out of range".to_owned()) }
    }

    fn new(digits: &str, power: Option<i32>, letters: &str) -> Self {
        let letters = letters.to_lowercase();
        let scaled = |by: i32| {
            let power = power.unwrap_or_default().saturating_add(by);
            (power, format!("{digits}e{power}").parse().unwrap_or(f64::INFINITY))
        };
        if letters.starts_with("mil") {
            // In formulas the simulator takes `mil` for milli.
            let micrometres = scaled(0).1 * 25.4;
            return Self { text: format!("{micrometres}u"), value: micrometres * 1e-6 };
        }
        let (by, letter) = match letters.chars().next() {
            Some('t') => (12, "t"),
            Some('g') => (9, "g"),
            Some('m') if letters.starts_with("meg") => (6, "meg"),
            Some('k') => (3, "k"),
            Some('m') => (-3, "m"),
            Some('u' | 'µ' | 'μ') => (-6, "u"),
            Some('n') => (-9, "n"),
            Some('p') => (-12, "p"),
            Some('f') => (-15, "f"),
            _ => (0, ""),
        };
        let (total, value) = scaled(by);
        let text = if power.is_some() { format!("{digits}e{total}") } else { format!("{digits}{letter}") };
        Self { text, value }
    }
}

fn taken(text: &str, belongs: impl Fn(char) -> bool) -> &str {
    &text[..text.find(|sign| !belongs(sign)).unwrap_or(text.len())]
}

/// `e-3` and its length.
fn power(text: &str) -> (Option<i32>, usize) {
    let Some(behind) = text.strip_prefix(['e', 'E']) else { return (None, 0) };
    let sign = usize::from(behind.starts_with(['+', '-']));
    let digits = taken(&behind[sign..], |sign| sign.is_ascii_digit()).len();
    match behind[..sign + digits].parse() {
        Ok(power) => (Some(power), 1 + sign + digits),
        Err(_) => (None, 0),
    }
}
