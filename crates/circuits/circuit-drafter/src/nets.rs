//! What the nets from before a change still tell while its steps are carried out.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use allsmith_electronics_model::{ComponentId, NetName, WireId};
use allsmith_electronics_state::{Net, Netlist};

pub struct Nets<'a> {
    before: &'a Netlist,
    /// What a net is called now, if that has changed.
    renamed: BTreeMap<NetName, NetName>,
    /// Nets that have lost something, by their names now, so that it is no longer certain which pins they have.
    loosened: BTreeSet<NetName>,
    /// The nets of all wires, once somebody has asked for one.
    by_wire: Option<HashMap<WireId, &'a NetName>>,
}

impl<'a> Nets<'a> {
    pub fn new(before: &'a Netlist) -> Self {
        Self { before, renamed: BTreeMap::new(), loosened: BTreeSet::new(), by_wire: None }
    }

    pub fn before(&self) -> &'a Netlist {
        self.before
    }

    /// Whether the pin is on the net for certain.
    pub fn is_on(&self, component: ComponentId, number: &str, net: &NetName) -> bool {
        let known = self.before.net_at(component, number);
        !self.loosened.contains(net) && known.is_some_and(|known| self.now(&known.name) == net)
    }

    /// The net that goes by this name although nobody has given it one.
    pub fn unnamed(&self, name: &NetName) -> Option<&'a Net> {
        self.before.net(name).filter(|net| !net.is_named && !self.renamed.contains_key(name))
    }

    /// Writing a name at a pin names whatever is drawn to it.
    pub fn name(&mut self, component: ComponentId, number: &str, name: &NetName) {
        let known = self.before.net_at(component, number).map(|net| &net.name);
        if let Some(known) = known.filter(|known| self.unnamed(known).is_some() && !self.loosened.contains(*known)) {
            self.rename(known, name);
        }
    }

    pub fn rename(&mut self, from: &NetName, to: &NetName) {
        for now in self.renamed.values_mut().filter(|now| *now == from) {
            *now = to.clone();
        }
        self.renamed.entry(from.clone()).or_insert_with(|| to.clone());
        if self.loosened.contains(from) {
            self.loosened.insert(to.clone());
        }
    }

    pub fn loosen(&mut self, net: &NetName) {
        self.loosened.insert(net.clone());
    }

    pub fn loosen_at(&mut self, component: ComponentId, number: &str) {
        if let Some(net) = self.before.net_at(component, number) {
            self.loosened.insert(self.now(&net.name).clone());
        }
    }

    pub fn loosen_wire(&mut self, wire: WireId) {
        let nets = self.before.nets().iter();
        let all = || nets.flat_map(|net| net.wires.iter().map(|wire| (*wire, &net.name))).collect();
        if let Some(net) = self.by_wire.get_or_insert_with(all).get(&wire).copied() {
            self.loosened.insert(self.now(net).clone());
        }
    }

    fn now<'n>(&'n self, name: &'n NetName) -> &'n NetName {
        self.renamed.get(name).unwrap_or(name)
    }
}
