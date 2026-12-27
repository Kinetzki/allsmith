//! Numbers of electrical size, and how they are read from the value of a component (A304).

use std::fmt;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use ts_rs::TS;

/// In the basic unit of what it says, such as volts, ohms or seconds. Always finite.
#[derive(Clone, Copy, Default, PartialEq, PartialOrd, Serialize, Deserialize, JsonSchema, TS)]
#[serde(try_from = "f64", into = "f64")]
#[ts(export, type = "number")]
pub struct Quantity(f64);

/// It is never "not a number".
impl Eq for Quantity {}

impl Quantity {
    pub const ZERO: Self = Self(0.0);

    pub const fn get(self) -> f64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("must be a finite number")]
pub struct NotFinite;

impl TryFrom<f64> for Quantity {
    type Error = NotFinite;
    fn try_from(value: f64) -> Result<Self, NotFinite> {
        value.is_finite().then_some(Self(value)).ok_or(NotFinite)
    }
}

impl From<Quantity> for f64 {
    fn from(quantity: Quantity) -> f64 {
        quantity.0
    }
}

impl fmt::Debug for Quantity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// A part that needs nothing but its value to be simulated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Passive {
    Resistor,
    Capacitor,
    Inductor,
}

impl Passive {
    /// The letters in front of the number in its reference tell what a part is.
    pub fn from_prefix(prefix: &str) -> Option<Self> {
        match prefix {
            "R" => Some(Self::Resistor),
            "C" => Some(Self::Capacitor),
            "L" => Some(Self::Inductor),
            _ => None,
        }
    }

    /// Reads values such as `4k7`, `100n` and `10uF/25V`. None when there is any doubt about what is meant.
    pub fn read(self, value: &str) -> Option<Quantity> {
        let words = value.split(|letter: char| letter == '/' || letter.is_whitespace());
        let mut words = words.filter(|word| !word.is_empty()).peekable();
        let first = words.next()?;
        let size = match words.next_if(|word| is_plain(first) && self.exponent(word).is_some()) {
            Some(unit) => self.size(&format!("{first}{unit}")),
            None => self.size(first),
        }?;
        while let Some(word) = words.next() {
            let with_unit = words.next_if(|unit| is_plain(word) && is_rating(&format!("{word}{unit}")));
            if with_unit.is_none() && !is_rating(word) {
                return None;
            }
        }
        Some(size)
    }

    fn size(self, text: &str) -> Option<Quantity> {
        let (whole, rest) = split_number(text);
        let number = match self.letter_as_point(rest) {
            Some((exponent, decimals)) if !whole.contains('.') => format!("{whole}.{decimals}e{exponent}"),
            _ => format!("{whole}e{}", self.exponent(rest)?),
        };
        let size = Quantity::try_from(number.parse::<f64>().ok()?).ok()?;
        (size > Quantity::ZERO || self == Self::Resistor).then_some(size)
    }

    /// In `4k7`, a letter for the size stands where the decimal point would be, and `R` does so when there is none.
    fn letter_as_point(self, rest: &str) -> Option<(i32, &str)> {
        let letter = rest.chars().next()?;
        let (decimals, unit) = split_number(&rest[letter.len_utf8()..]);
        let exponent =
            if letter == 'R' && self == Self::Resistor { 0 } else { self.prefix(&rest[..letter.len_utf8()])? };
        let is_whole = !decimals.is_empty() && !decimals.contains('.');
        (is_whole && (unit.is_empty() || self.unit(unit) == Some(""))).then_some((exponent, decimals))
    }

    /// The power of ten that letters for size and unit stand for.
    fn exponent(self, letters: &str) -> Option<i32> {
        match self.unit(letters) {
            Some("") => Some(0),
            Some(prefix) => self.prefix(prefix),
            // `10` alone could be meant as microfarads or picofarads.
            None if letters.is_empty() => (self == Self::Resistor).then_some(0),
            None => self.prefix(letters),
        }
    }

    /// What stands in front of the unit, if there is one.
    fn unit(self, letters: &str) -> Option<&str> {
        let units: &[&str] = match self {
            // Omega and the ohm sign look the same.
            Self::Resistor => &["\u{3A9}", "\u{2126}", "ohms", "Ohms", "ohm", "Ohm", "R"],
            Self::Capacitor => &["F"],
            Self::Inductor => &["H"],
        };
        let small = match self {
            Self::Resistor => None,
            Self::Capacitor => letters.strip_suffix('f'),
            Self::Inductor => letters.strip_suffix('h'),
        };
        let before = units.iter().find_map(|unit| letters.strip_suffix(unit));
        before.or(small.filter(|prefix| !prefix.is_empty()))
    }

    /// Only sizes that such a part can have. `10M` at a capacitor is a mistake, or an old way to write microfarads.
    fn prefix(self, letters: &str) -> Option<i32> {
        match letters {
            "m" => Some(-3),
            // The micro sign and mu look the same.
            "u" | "\u{B5}" | "\u{3BC}" => Some(-6),
            "n" if self != Self::Resistor => Some(-9),
            "p" if self != Self::Resistor => Some(-12),
            "k" | "K" if self == Self::Resistor => Some(3),
            "M" | "Meg" | "MEG" | "meg" if self == Self::Resistor => Some(6),
            "G" | "g" if self == Self::Resistor => Some(9),
            _ => None,
        }
    }
}

/// Whether two values stand for the same part. Capitals only count where they tell a thousandth from a million (A456).
pub(crate) fn is_same_value(one: &str, other: &str) -> bool {
    let (one, other) = (one.trim(), other.trim());
    // Of all sizes, only that of a resistor can be either.
    let sizes = Passive::Resistor.read(one).zip(Passive::Resistor.read(other));
    one.to_lowercase() == other.to_lowercase() && sizes.is_none_or(|(one, other)| one == other)
}

fn split_number(text: &str) -> (&str, &str) {
    text.split_at(text.find(|letter: char| !letter.is_ascii_digit() && letter != '.').unwrap_or(text.len()))
}

fn is_plain(text: &str) -> bool {
    split_number(text).1.is_empty()
}

/// What often stands behind the size: the voltage, power, current or tolerance that a part is made for, or the material
/// of a capacitor.
fn is_rating(word: &str) -> bool {
    let (number, unit) = split_number(word.trim_start_matches('±'));
    if number.is_empty() {
        let letters: Vec<char> = word.chars().collect();
        return matches!(
            letters[..],
            ['C', '0' | 'O', 'G'] | ['N', 'P', '0' | 'O'] | ['X' | 'Y' | 'Z', '4'..='9', 'A'..='Z']
        );
    }
    number.parse::<f64>().is_ok() && matches!(unit, "V" | "v" | "kV" | "VDC" | "VAC" | "W" | "mW" | "A" | "mA" | "%")
}
