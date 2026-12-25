use std::{cmp::Reverse, collections::BTreeMap};

use allsmith_electronics_model::{ComponentId, NetName};
use allsmith_electronics_state::{Net, Netlist};

/// A pin by its component and its number, which is also that of its pads.
pub type Pin<'a> = (ComponentId, &'a str);

pub fn pins_of(net: &Net) -> impl Iterator<Item = Pin<'_>> {
    net.pins.iter().map(|pin| (pin.component, pin.number.as_str()))
}

/// The nets that these pins belong to now, the one with most of them first. Where several have as many, `favourite`
/// comes first, then the one with the first pin.
pub fn heirs<'a, 'p>(pins: impl Iterator<Item = Pin<'p>>, favourite: &NetName, after: &'a Netlist) -> Vec<&'a NetName> {
    let mut found: BTreeMap<&NetName, (usize, Reverse<usize>)> = BTreeMap::new();
    for (index, (component, number)) in pins.enumerate() {
        if let Some(net) = after.net_at(component, number) {
            found.entry(&net.name).or_insert((0, Reverse(index))).0 += 1;
        }
    }
    let mut heirs: Vec<_> = found.into_iter().collect();
    heirs.sort_by_key(|(name, (pins, first))| Reverse((*pins, *name == favourite, *first)));
    heirs.into_iter().map(|(name, _)| name).collect()
}

/// The net with most of the old one's pins. Where several have as many, the one that kept the name, otherwise the one
/// with the first pin. A net without any of its pins left has none, and its copper keeps the name.
pub fn successor<'a>(old: &Net, after: &'a Netlist) -> Option<&'a NetName> {
    heirs(pins_of(old), &old.name, after).first().copied()
}
