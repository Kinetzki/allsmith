//! The names of nets, by the rules of KiCad 10 (`CONNECTION_SUBGRAPH::ResolveDrivers` and
//! `SCH_PIN::GetDefaultNetName`).

use std::collections::{HashMap, HashSet};

use crate::pins::ComponentPin;

/// What can give a net its name, the strongest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Strength {
    SupplySymbol,
    HiddenPin,
    Written,
}

/// The least of several names is the one that the net gets.
pub type Rank<'a> = (Strength, bool, &'a str);

pub fn rank(strength: Strength, name: &str) -> Rank<'_> {
    (strength, is_after_pad(name), name)
}

/// KiCad prefers every other name to one that looks as if it had been made up after a pad.
fn is_after_pad(name: &str) -> bool {
    name.contains("-Pad")
}

/// The pin after which a net without a name is called, and that name. `is_open` says that the net leads nowhere, or
/// that one of its pins is meant to stay unconnected.
pub fn automatic<'a, 'p>(pins: &'p [ComponentPin<'a>], is_open: bool) -> Option<(String, &'p ComponentPin<'a>)> {
    let names = pins.iter().map(|pin| (after_pin(pin, is_open), pin));
    names.min_by(|(name, pin), (other_name, other)| {
        let rank = |name: &str, pin: &ComponentPin| (!pin.component.presence.on_board, is_after_pad(name));
        let by_rank = rank(name, pin).cmp(&rank(other_name, other));
        by_rank.then_with(|| name.cmp(other_name)).then_with(|| pin.order(other))
    })
}

fn after_pin(pin: &ComponentPin, is_open: bool) -> String {
    let start = if is_open { "unconnected" } else { "Net" };
    let (reference, number) = (&pin.component.reference, pin.number);
    match pin.symbol {
        Some((unit, known)) if !known.name.is_empty() && known.name != number => {
            let name: String = known.name.chars().filter(|letter| !letter.is_control()).collect();
            let pad = if is_open || unit.shares_name(known) { format!("-Pad{number}") } else { String::new() };
            format!("{start}-({reference}{}-{name}{pad})", unit.suffix)
        }
        _ => format!("{start}-({reference}-Pad{number})"),
    }
}

/// Keeps names apart, as KiCad does: the second `Net-(R1-Pad1)` becomes `Net-(R1-Pad1)_1`.
#[derive(Default)]
pub struct FreeNames {
    taken: HashSet<String>,
    last_numbers: HashMap<String, u32>,
}

impl FreeNames {
    pub fn take(&mut self, name: String) -> String {
        if self.taken.insert(name.clone()) {
            return name;
        }
        let number = self.last_numbers.entry(name.clone()).or_default();
        loop {
            *number += 1;
            let free = format!("{name}_{number}");
            if self.taken.insert(free.clone()) {
                return free;
            }
        }
    }
}
