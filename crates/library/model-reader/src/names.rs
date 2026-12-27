//! Names of a file, and those under which they are written.

use crate::functions;

/// The simulator copies names without looking at how long they are.
const MAX_CHARS: usize = 100;

/// Its own words in formulas, besides the functions that a file may use, and those that it looks for on whole lines.
const RESERVED: [&str; 25] = [
    "ac",
    "agauss",
    "aunif",
    "e",
    "gauss",
    GROUND,
    "hertz",
    "last",
    "off",
    "pi",
    "print",
    "save",
    "sqr",
    "t_abs",
    "t_measured",
    "t_rel_global",
    "tc",
    "temp",
    "temper",
    "ternary_fcn",
    "time",
    "unif",
    "var",
    "vec",
    "vt",
];

/// Words that it replaces or looks for anywhere on a line, also within the name of a net.
const MISTAKEN: [&str; 6] = ["noiseless", "table", "temp", "temper", "value", "vt"];

/// Puts 0 into a line wherever it stands alone, unless the part has a pin of this name.
const GROUND: &str = "gnd";

/// Words in the name of a model or a part that it replaces, or that make it crash.
const UNUSABLE: [&str; 4] = ["t_abs", "t_measured", "t_rel_global", "temper"];

/// What ends such a word.
const SEPARATORS: &str = "+-/<>?:|&^!%\\";

/// Names count without case.
pub fn key(name: &str) -> String {
    name.to_ascii_lowercase()
}

/// The name of a net, an element, a model or a part, if it can be written.
pub fn checked(word: &str) -> Result<&str, String> {
    let is_allowed =
        |sign: char| sign.is_ascii_alphanumeric() || "$#.[]~@_".contains(sign) || SEPARATORS.contains(sign);
    // `//` begins a comment.
    if word.is_empty() || word.len() > MAX_CHARS || !word.chars().all(is_allowed) || word.contains("//") {
        return Err(not_a_name(word));
    }
    Ok(word)
}

/// The name of a model or a part.
pub fn defined(word: &str) -> Result<&str, String> {
    let is_unusable = |piece: &str| UNUSABLE.contains(&key(piece).as_str());
    if is_ground(word) || word.split(|sign| SEPARATORS.contains(sign)).any(is_unusable) {
        return Err(format!("it cannot be called {word}"));
    }
    checked(word)
}

pub fn is_ground(word: &str) -> bool {
    word.eq_ignore_ascii_case(GROUND)
}

/// The nearest name that a part can have. It is short enough for a number behind it.
pub fn usable(text: &str) -> String {
    let usable = |sign: char| if sign.is_ascii_alphanumeric() || "+-._".contains(sign) { sign } else { '_' };
    let name: String = text.chars().map(usable).take(MAX_CHARS / 2).collect();
    if defined(&name).is_ok() { name } else { name.replace(['+', '-'], "_") + "_" }
}

/// The name of a value or of a function, if it can stand in a formula.
pub fn identifier(word: &str) -> Result<&str, String> {
    let begins_well = word.starts_with(|sign: char| sign.is_ascii_alphabetic() || sign == '_');
    let goes_on_well = word.chars().all(|sign| sign.is_ascii_alphanumeric() || sign == '_');
    if !begins_well || !goes_on_well || word.len() > MAX_CHARS {
        return Err(not_a_name(word));
    }
    Ok(word)
}

fn not_a_name(word: &str) -> String {
    if word.is_empty() { "a name is missing".to_owned() } else { format!("`{word}` cannot be a name") }
}

/// The name of a net or an element, so that the simulator does not take a part of it for its own word.
pub fn unmistakable(name: &str) -> String {
    let marked = name.split_inclusive(|sign| SEPARATORS.contains(sign)).map(|piece| {
        let word = piece.trim_end_matches(|sign| SEPARATORS.contains(sign));
        let mark = if MISTAKEN.contains(&key(word).as_str()) { "_" } else { "" };
        format!("{word}{mark}{}", &piece[word.len()..])
    });
    marked.collect()
}

/// The name of a value or a function that the file defines. The simulator would go on using its own.
pub fn own(name: &str) -> String {
    let key = key(name);
    let is_taken = RESERVED.contains(&key.as_str()) || functions::known(&key).is_some();
    if is_taken { format!("{name}_") } else { name.to_owned() }
}
