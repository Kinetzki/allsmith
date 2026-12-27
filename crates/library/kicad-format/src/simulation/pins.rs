//! Which pin of a symbol is which pin of its model.

use std::collections::BTreeSet;

use allsmith_electronics_model::{ModelCopy, SimulationModel, Symbol, matching_pins};
use allsmith_model_reader::{Model, ModelKind};

/// What KiCad calls the pins of a model, in its order, and what they are called in the text of the model.
pub type Names = Vec<(String, String)>;

pub const NO_PINS: &str = "none of its pins belongs to a pin of the model";

/// Where KiCad has those pins of a model that the field does not name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Others {
    /// At the pins of the symbol, one after the other.
    InOrder,
    /// At the pin of the symbol whose number is their place at the model.
    ByNumber,
    Open,
}

pub fn names(pairs: &[(&str, &str)]) -> Names {
    pairs.iter().map(|(kicad, own)| ((*kicad).to_owned(), (*own).to_owned())).collect()
}

pub fn names_of(model: &Model) -> Names {
    match model.kind {
        ModelKind::Resistor | ModelKind::Capacitor | ModelKind::Inductor => names(&[("+", "1"), ("-", "2")]),
        ModelKind::Switch | ModelKind::CurrentSwitch => {
            names(&[("ctrl+", "C+"), ("ctrl-", "C-"), ("no+", "1"), ("no-", "2")])
        }
        _ => own_names(&model.pins),
    }
}

pub fn own_names(pins: &[String]) -> Names {
    pins.iter().map(|pin| (pin.clone(), pin.clone())).collect()
}

/// Those of a symbol, each once, in the order in which KiCad counts them.
pub fn numbers(symbol: &Symbol) -> Vec<&str> {
    let mut numbers: Vec<&str> = symbol.pins().map(|pin| pin.number.as_str()).collect();
    numbers.sort_by_key(|number| order(number));
    numbers.dedup();
    numbers
}

/// `10` stands behind `9`, and `A10` behind `A9`.
fn order(number: &str) -> (&str, u64, &str) {
    let digit = |sign: char| sign.is_ascii_digit();
    let (letters, behind) = number.split_at(number.find(digit).unwrap_or(number.len()));
    let (digits, rest) = behind.split_at(behind.find(|sign| !digit(sign)).unwrap_or(behind.len()));
    (letters, digits.parse().unwrap_or(u64::MAX), rest)
}

/// The number of a pin of the symbol, and what it is at the model.
pub fn pairs(field: &str) -> impl Iterator<Item = (&str, &str)> {
    field.split_whitespace().filter_map(|pair| pair.split_once('='))
}

/// One field for all units of a part. The first unit that says something about a pin counts.
pub fn merged<'a>(fields: impl Iterator<Item = &'a str>) -> String {
    let mut known = BTreeSet::new();
    let all = fields.flat_map(pairs).filter(|(number, _)| known.insert(*number));
    all.map(|(number, pin)| format!("{number}={pin}")).collect::<Vec<_>>().join(" ")
}

/// As the field says it. A pin that is said to be at a number that the symbol does not have stays open, as in KiCad.
pub fn said(field: &str, names: &Names, symbol: &Symbol, others: Others) -> Result<ModelCopy, String> {
    let numbers = numbers(symbol);
    let usual = |place: usize| match others {
        Others::InOrder => numbers.get(place).map(|number| (*number).to_owned()),
        Others::ByNumber => Some((place + 1).to_string()),
        Others::Open => None,
    };
    let mut places: Vec<Option<String>> = (0..names.len()).map(usual).collect();
    for (number, name) in pairs(field) {
        let place = found(names, name).ok_or_else(|| format!("the model has no pin `{name}`"))?;
        places[place] = Some(number.to_owned());
    }
    let is_there = |number: &String| numbers.contains(&number.as_str());
    let pins = names.iter().zip(places);
    let pins = pins.filter_map(|((_, own), number)| Some((own.clone(), number.filter(is_there)?)));
    let copy: ModelCopy = pins.collect();
    if copy.is_empty() { Err(NO_PINS.to_owned()) } else { Ok(copy) }
}

/// The copies of a model inside of a part, with the numbers that the pins of the part are at.
pub fn through(copies: Vec<ModelCopy>, part: &ModelCopy) -> Result<Vec<ModelCopy>, String> {
    let at = |(pin, inside): (String, String)| Some((pin, part.get(&inside)?.clone()));
    let copies = copies.into_iter().map(|copy| copy.into_iter().filter_map(at).collect());
    let copies: Vec<ModelCopy> = copies.filter(|copy: &ModelCopy| !copy.is_empty()).collect();
    if copies.is_empty() { Err(NO_PINS.to_owned()) } else { Ok(copies) }
}

/// Its place, by its name or by its number among those of the model.
fn found(names: &Names, name: &str) -> Option<usize> {
    // KiCad has them in brackets when they may stay open.
    let name = name.trim_start_matches('<').trim_end_matches('>');
    let by_name = names.iter().position(|(kicad, _)| kicad == name);
    let by_name = by_name.or_else(|| names.iter().position(|(kicad, _)| kicad.eq_ignore_ascii_case(name)));
    by_name.or_else(|| name.parse::<usize>().ok()?.checked_sub(1).filter(|place| *place < names.len()))
}

/// One after the other, for parts whose pins have no names that say more.
pub fn in_order(names: &Names, symbol: &Symbol) -> Result<ModelCopy, String> {
    let numbers = numbers(symbol);
    if numbers.len() != names.len() {
        return Err(format!("the model has {} pins, and the symbol {}", names.len(), numbers.len()));
    }
    Ok(names.iter().zip(numbers).map(|((_, own), number)| (own.clone(), number.to_owned())).collect())
}

/// By what the pins are called on both sides (A320).
pub fn by_name(model: &SimulationModel, symbol: &Symbol) -> Result<Vec<ModelCopy>, String> {
    matching_pins(model, symbol).ok_or_else(|| "it is not clear which pin of the model is which".to_owned())
}
