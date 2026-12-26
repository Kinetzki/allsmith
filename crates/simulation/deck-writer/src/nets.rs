//! The nets of a circuit, as the simulator counts them, and which of them something holds at a voltage.

use std::collections::BTreeMap;

use allsmith_doc_checks::{DocError, invalid};
use allsmith_electronics_model::{NetName, Place, Supply, TestSetup};
use allsmith_electronics_state::{CircuitState, Netlist};
use allsmith_simulation_state::{Names, ZERO};

use crate::parts::Element;

/// A net by its number. 0 is the one at 0 V.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct NetNumber(usize);

impl NetNumber {
    pub const ZERO: Self = Self(0);
}

pub struct Nets<'a> {
    netlist: &'a Netlist,
    /// The one at 0 V first, the others sorted by name.
    names: Vec<NetName>,
    numbers: BTreeMap<NetName, NetNumber>,
    /// Leads from each net to another one that current can flow to at rest, and in the end to one that stands for all
    /// that are connected like this.
    leads_to: Vec<usize>,
}

impl<'a> Nets<'a> {
    pub fn new(state: &'a CircuitState, setup: &TestSetup) -> Result<Self, DocError> {
        let zero = zero_net(state, setup)?;
        let others = state.netlist.nets().iter().map(|net| net.name.clone()).filter(|name| *name != zero);
        let names: Vec<NetName> = [zero.clone()].into_iter().chain(others).collect();
        let numbers = names.iter().enumerate().map(|(index, name)| (name.clone(), NetNumber(index))).collect();
        let leads_to = (0..names.len()).collect();
        Ok(Self { netlist: &state.netlist, names, numbers, leads_to })
    }

    /// Without the one at 0 V.
    pub fn count(&self) -> usize {
        self.names.len() - 1
    }

    /// Without the one at 0 V.
    pub fn all(&self) -> impl Iterator<Item = NetNumber> + use<> {
        (1..self.names.len()).map(NetNumber)
    }

    pub fn name(&self, net: NetNumber) -> String {
        net.0.checked_sub(1).map_or_else(|| ZERO.to_owned(), Names::of_net)
    }

    pub fn known_as(&self, net: NetNumber) -> &NetName {
        &self.names[net.0]
    }

    pub fn into_names(mut self) -> Vec<NetName> {
        self.names.split_off(1)
    }

    /// None when nothing can flow through the part, because one of its pins is open or both are in the same net.
    pub fn ends(&self, element: &Element) -> Option<[NetNumber; 2]> {
        let [from, to] = element.pins.each_ref().map(|number| {
            let net = self.netlist.net_at(element.component, number)?;
            self.numbers.get(&net.name).copied()
        });
        let ends = [from?, to?];
        (ends[0] != ends[1]).then_some(ends)
    }

    /// The two nets that something in the test setup is connected to.
    pub fn places(
        &self,
        plus: &Place,
        minus: Option<&Place>,
        list: &str,
        index: usize,
    ) -> Result<[NetNumber; 2], DocError> {
        let find = |end: &str, place: &Place| {
            let Place::Net(name) = place;
            let missing = || invalid(format!("{list}[{index}].{end}"), format!("the circuit has no net {name}"));
            self.numbers.get(name).copied().ok_or_else(missing)
        };
        let ends = [find("plus", plus)?, minus.map_or(Ok(NetNumber::ZERO), |place| find("minus", place))?];
        if ends[0] == ends[1] {
            return Err(invalid(format!("{list}[{index}].plus"), "must be another net than the one at 0 V"));
        }
        Ok(ends)
    }

    /// Current can flow between the two at rest.
    pub fn connect(&mut self, a: NetNumber, b: NetNumber) {
        let (a, b) = (self.last(a.0), self.last(b.0));
        // So the lowest number stands for all, which is 0 wherever 0 V is among them.
        self.leads_to[a.max(b)] = a.min(b);
    }

    fn last(&mut self, mut net: usize) -> usize {
        while self.leads_to[net] != net {
            self.leads_to[net] = self.leads_to[self.leads_to[net]];
            net = self.leads_to[net];
        }
        net
    }

    /// The nets without a way to 0 V, in groups that are connected with each other.
    pub fn held(&mut self) -> Vec<Vec<NetNumber>> {
        let mut groups: BTreeMap<usize, Vec<NetNumber>> = BTreeMap::new();
        for net in 0..self.names.len() {
            groups.entry(self.last(net)).or_default().push(NetNumber(net));
        }
        groups.remove(&0);
        groups.into_values().collect()
    }
}

/// The one that the test setup names, or `GND`, or the only one with a ground symbol (A303).
fn zero_net(state: &CircuitState, setup: &TestSetup) -> Result<NetName, DocError> {
    let is_there = |name: &NetName| state.netlist.net(name).is_some();
    if let Some(zero) = &setup.zero {
        let missing = || invalid("zero", format!("the circuit has no net {zero}"));
        return is_there(zero).then(|| zero.clone()).ok_or_else(missing);
    }
    let usual = NetName::new("GND");
    if is_there(&usual) {
        return Ok(usual);
    }
    let supplies = state.circuit.pages.iter().flat_map(|page| &page.supplies);
    let mut grounds: Vec<_> = supplies.filter(|supply| is_ground(state, supply)).map(|supply| &supply.net).collect();
    grounds.sort();
    grounds.dedup();
    match grounds[..] {
        [only] if is_there(only) => Ok(only.clone()),
        _ => Err(invalid("zero", "is missing, and the circuit has no net GND. Name the net that counts as 0 V")),
    }
}

/// KiCad's ground symbols are called GND, GNDA, GNDPWR, Earth and the like.
fn is_ground(state: &CircuitState, supply: &Supply) -> bool {
    let name = state.symbols.get(&supply.symbol).map_or("", |symbol| &symbol.name);
    name.starts_with("GND") || name.starts_with("Earth")
}
