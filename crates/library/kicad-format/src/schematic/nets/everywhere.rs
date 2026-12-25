//! Names that hold everywhere: those of global labels, of supplies and of the nets of global buses.

use std::{
    cmp::Reverse,
    collections::{HashMap, HashSet},
    rc::Rc,
};

use super::{
    joined::Joined,
    written::{Name, Strength},
};
use crate::schematic::{losses::Losses, tree::Tree};

pub(super) struct Everywhere<'n> {
    /// The first of a net is its name.
    names: Vec<&'n mut Name>,
    numbers: HashMap<Rc<str>, usize>,
    /// The numbers of names that mean the same net, because they stand at one net on some sheet.
    same: Joined,
}

impl<'n> Everywhere<'n> {
    /// To be asked when everything within sheets is joined, but nothing beyond them. `order` is that of the pages.
    pub fn new(joined: &mut Joined, names: &'n mut [Name], tree: &Tree<'_>, order: &[usize]) -> Self {
        let mut nets_with = |is_it: fn(Strength) -> bool| -> HashSet<usize> {
            names.iter().filter(|name| is_it(name.strength)).map(|name| joined.first(name.item)).collect()
        };
        let (with_pins, with_labels) = (nets_with(Strength::is_of_sheet_pin), nets_with(Strength::leads_upwards));
        let visits = visits(tree, order);
        let holding = names.iter_mut().filter(|name| name.strength.holds_everywhere());
        let mut holding: Vec<_> = holding.map(|name| (joined.first(name.item), name)).collect();
        holding.sort_by(|(a_net, a), (b_net, b)| {
            // KiCad begins where a net does not lead on both upwards and downwards.
            let is_between = |net: &usize| with_pins.contains(net) && with_labels.contains(net);
            let key = |net: &usize, name: &Name| {
                (name.strength == Strength::OfGlobalBus, is_between(net), visits[name.sheet], Reverse(name.strength))
            };
            key(a_net, a).cmp(&key(b_net, b)).then_with(|| a.text.cmp(&b.text))
        });

        let mut everywhere = Self { names: Vec::new(), numbers: HashMap::new(), same: Joined::default() };
        let mut firsts = HashMap::new();
        for (net, name) in holding {
            let same = &mut everywhere.same;
            let number = *everywhere.numbers.entry(Rc::clone(&name.text)).or_insert_with(|| same.add(1));
            let (first, strength) = *firsts.entry(net).or_insert((number, name.strength));
            if name.strength == Strength::OfGlobalBus && strength != name.strength && first != number {
                name.strength = Strength::Beaten;
            } else {
                same.join(number, first);
                everywhere.names.push(name);
            }
        }
        everywhere
    }

    /// Joins all nets of the same name. By now, those of different sheets have to be joined where the pins of a sheet
    /// lead to its labels.
    ///
    /// Such a net can have different names above a sheet and in it. Then the first one names it on all sheets, as in
    /// `CONNECTION_GRAPH::propagateToNeighbors`, and what has the other name elsewhere stays a net of its own.
    pub fn join<'a>(mut self, joined: &mut Joined, tree: &Tree<'a>, losses: &mut Losses<'a>) {
        let nets: Vec<usize> = self.names.iter().map(|name| joined.first(name.item)).collect();
        let mut winners = HashMap::new();
        for (name, net) in self.names.iter().zip(&nets) {
            winners.entry(*net).or_insert(self.numbers[&name.text]);
        }
        for (name, net) in self.names.iter().zip(&nets).filter(|(name, _)| name.strength == Strength::HiddenPin) {
            let (own, winner) = (self.same.first(self.numbers[&name.text]), self.same.first(winners[net]));
            if own != winner {
                // For our netlister, such a pin always belongs to the net of its name (A121).
                self.same.join(own, winner);
                losses.add(&tree.sheets[name.sheet].file.name, "hidden supply pins that join two nets", name.origin);
            }
        }
        let mut items = HashMap::new();
        for (name, net) in self.names.into_iter().zip(nets) {
            let winner = self.same.first(winners[&net]);
            joined.join(*items.entry(winner).or_insert(name.item), name.item);
            if self.same.first(self.numbers[&name.text]) != winner {
                name.strength = Strength::Beaten;
            }
        }
    }
}

/// When KiCad comes to each sheet. It goes from page to page, but takes all sheets of a file with the first of them.
fn visits(tree: &Tree<'_>, order: &[usize]) -> Vec<(usize, usize)> {
    let mut first_pages = HashMap::new();
    let mut visits = vec![(0, 0); order.len()];
    for (page, sheet) in order.iter().enumerate() {
        visits[*sheet] = (*first_pages.entry(&tree.sheets[*sheet].file.name).or_insert(page), page);
    }
    visits
}
