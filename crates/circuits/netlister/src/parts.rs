use std::collections::{BTreeMap, BTreeSet};

use allsmith_electronics_model::{Pin, Symbol, SymbolUnit};

/// A symbol with what the names of its pins depend on.
pub struct Part<'a> {
    pub units: Vec<Unit<'a>>,
    numbers: BTreeSet<&'a str>,
}

pub struct Unit<'a> {
    pub pins: &'a [Pin],
    /// What stands behind the reference when the symbol has several units, such as `B`.
    pub suffix: String,
    shared_names: BTreeSet<&'a str>,
}

impl<'a> Part<'a> {
    pub fn new(symbol: &'a Symbol) -> Self {
        let has_several = symbol.units.len() > 1;
        let units = symbol.units.iter().enumerate().map(|(index, unit)| Unit {
            pins: &unit.pins,
            suffix: if has_several { suffix(unit, index) } else { String::new() },
            shared_names: shared_names(&unit.pins),
        });
        Self { units: units.collect(), numbers: symbol.pins().map(|pin| pin.number.as_str()).collect() }
    }

    pub fn has_pin(&self, number: &str) -> bool {
        self.numbers.contains(number)
    }
}

impl Unit<'_> {
    /// Whether another pin of the unit is called like this one.
    pub fn shares_name(&self, pin: &Pin) -> bool {
        self.shared_names.contains(pin.name.as_str())
    }
}

/// A to Z, then AA, AB and so on, unless the unit has a name of its own.
fn suffix(unit: &SymbolUnit, index: usize) -> String {
    if !unit.name.is_empty() {
        return unit.name.clone();
    }
    let mut letters = Vec::new();
    let mut rest = index + 1;
    while rest > 0 {
        letters.push(char::from(b'A' + ((rest - 1) % 26) as u8));
        rest = (rest - 1) / 26;
    }
    letters.iter().rev().collect()
}

fn shared_names(pins: &[Pin]) -> BTreeSet<&str> {
    let mut numbers = BTreeMap::new();
    let connecting = pins.iter().filter(|pin| pin.connects());
    let repeated = connecting.filter(|pin| *numbers.entry(&pin.name).or_insert(&pin.number) != &pin.number);
    repeated.map(|pin| pin.name.as_str()).collect()
}
