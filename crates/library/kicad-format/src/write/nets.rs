//! What nets are called in KiCad's files.

use std::collections::{BTreeMap, BTreeSet};

use allsmith_electronics_model::NetName;

use crate::{
    buses,
    net_names::{self, UNCONNECTED},
};

/// Every net keeps its name, unless KiCad reads something else from it: a bus, a pin that leads nowhere, or a
/// character by its name.
#[derive(Debug, Default)]
pub(super) struct NetNames {
    /// For the others.
    replaced: BTreeMap<NetName, String>,
}

impl NetNames {
    /// From the names of all nets that somebody named. Two of them never become one (A118).
    pub fn new<'n>(nets: impl IntoIterator<Item = &'n NetName>) -> Self {
        let nets: BTreeSet<&NetName> = nets.into_iter().collect();
        let mut taken: BTreeSet<String> = nets.iter().map(|net| net.as_str().to_owned()).collect();
        let mut replaced = BTreeMap::new();
        for net in nets.into_iter().filter(|net| !can_hold(net.as_str())) {
            let name = without_meaning(net.as_str());
            let numbered = (2_u32..).map(|number| format!("{name}_{number}"));
            let free = std::iter::once(name.clone()).chain(numbered).find(|name| taken.insert(name.clone()));
            replaced.insert(net.clone(), free.unwrap_or(name));
        }
        Self { replaced }
    }

    /// How many have another name in KiCad.
    pub fn replaced(&self) -> usize {
        self.replaced.len()
    }

    /// As people see it in KiCad.
    pub fn shown<'n>(&'n self, net: &'n NetName) -> &'n str {
        self.replaced.get(net).map_or(net.as_str(), String::as_str)
    }

    /// As it stands in a file of a board.
    pub fn written(&self, net: &NetName) -> String {
        net_names::written(self.shown(net))
    }
}

fn can_hold(name: &str) -> bool {
    !name.starts_with(UNCONNECTED)
        && buses::parse(name).is_none()
        && net_names::shown(&net_names::written(name)) == name
}

/// Neither round brackets nor a capital letter mean anything to KiCad.
fn without_meaning(name: &str) -> String {
    let name = name.replace(['[', '{'], "(").replace([']', '}'], ")");
    if name.starts_with(UNCONNECTED) { name.replacen('u', "U", 1) } else { name }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t_kicad_05_nets_keep_their_names_where_kicad_can_hold_them() {
        let names = ["GND", "I/O", "/SDA", "~{RD/WR}", "+3V3", "Net-(R1-Pad1)", "a b", "\u{202e}x", "D(0..7)"];
        let nets = names.map(NetName::new);
        let written = NetNames::new(&nets);
        assert_eq!(written.replaced(), 0);
        for net in &nets {
            assert_eq!(net_names::shown(&written.written(net)), net.as_str());
        }
    }

    #[test]
    fn t_kicad_05_no_two_nets_become_one() {
        let names = ["D[0..7]", "D(0..7)", "{slash}", "/", "unconnected-(R1-Pad1)", "X{A B}"];
        let nets = names.map(NetName::new);
        let written = NetNames::new(&nets);
        let in_kicad: BTreeSet<String> = nets.iter().map(|net| net_names::shown(&written.written(net))).collect();
        assert_eq!(in_kicad.len(), names.len());
        assert_eq!(written.shown(&nets[0]), "D(0..7)_2");
        assert_eq!(written.shown(&nets[2]), "(slash)");
        assert_eq!(written.shown(&nets[4]), "Unconnected-(R1-Pad1)");
        assert_eq!(written.replaced(), 4);
    }
}
