//! The nets of a board. KiCad 8 and 9 number them, KiCad 10 names them where they are used.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use allsmith_electronics_model::{NetName, Rules};

use crate::{
    KicadError, escapes,
    net_names::{self, UNCONNECTED},
    reader::{List, Word, shortened},
    settings::Settings,
};

/// Until everything is read, a net has the name that stands in the file. It tells an escaped `/`, which someone wrote
/// into a name, from one between a sheet and a name on it.
#[derive(Default)]
pub struct Nets {
    /// None for a number that stands for no net.
    numbered: HashMap<i64, Option<NetName>>,
    written: HashMap<String, NetName>,
}

impl Nets {
    /// `(net 5 "GND")`, as files before KiCad 10 list them at their beginning.
    pub fn read_entry(&mut self, list: &mut List<'_, '_>) -> Result<(), KicadError> {
        let number = list.word()?;
        let number = as_net_number(number).ok_or_else(|| {
            list.error_at(number, format!("`{}` is not the number of a net", shortened(number.raw())))
        })?;
        let name = self.named(list.word()?.raw());
        self.numbered.insert(number, name);
        Ok(())
    }

    /// The net of an item: `(net "GND")`, or `(net 5)` in files with a list of nets, where a name can follow.
    pub fn read(&mut self, list: &mut List<'_, '_>) -> Result<Option<NetName>, KicadError> {
        let word = list.word()?;
        match as_net_number(word) {
            None => Ok(self.named(word.raw())),
            Some(..=0) => Ok(None),
            Some(number) => {
                let net = self.numbered.get(&number).cloned();
                net.ok_or_else(|| list.error_at(word, format!("the board has no net with the number {number}")))
            }
        }
    }

    fn named(&mut self, written: &str) -> Option<NetName> {
        if written.is_empty() {
            return None;
        }
        if let Some(net) = self.written.get(written) {
            return Some(net.clone());
        }
        let net = NetName::new(written);
        self.written.insert(written.to_owned(), net.clone());
        Some(net)
    }

    /// `at_pads` has the net of every pad, once for each number in each footprint. KiCad also makes up a net for a pad
    /// that leads nowhere. That is one only if wires join it with another such pad.
    pub fn new_names<'n>(&self, at_pads: impl Iterator<Item = &'n NetName>) -> NewNames {
        let mut pads: HashMap<&NetName, u32> = HashMap::new();
        at_pads.for_each(|net| *pads.entry(net).or_default() += 1);
        let is_net = |net: &NetName| !leads_nowhere(net) || pads.get(net).is_some_and(|count| *count > 1);
        let written = self.written.iter().filter(|(_, net)| is_net(net));
        let written: BTreeSet<&str> = written.map(|(written, _)| written.as_str()).collect();
        let full: Vec<(&str, String)> = written.into_iter().map(|written| (written, full_name(written))).collect();
        let in_kicad: BTreeSet<&str> = full.iter().map(|(_, full)| full.as_str()).collect();
        let mut taken = BTreeSet::new();
        let mut numbers: BTreeMap<&str, u32> = BTreeMap::new();
        let mut names = BTreeMap::new();
        for (written, full) in &full {
            let short = name_on_top_sheet(written, full).filter(|short| !in_kicad.contains(short));
            let wanted = short.unwrap_or(full);
            // Counted on for every name, because a strange file can write one name in very many ways.
            let number = numbers.entry(wanted).or_insert(1);
            let mut name = wanted.to_owned();
            while taken.contains(&name) || (*number > 1 && in_kicad.contains(name.as_str())) {
                *number += 1;
                name = format!("{wanted}_{number}");
            }
            names.insert(NetName::new(written), Names { in_kicad: NetName::new(full), ours: NetName::new(&name) });
            taken.insert(name);
        }
        NewNames(names)
    }
}

/// Says so of a pad whose net KiCad has made up. Each such pad has its own, even if several have the same number.
pub fn leads_nowhere(net: &NetName) -> bool {
    net.as_str().starts_with(UNCONNECTED)
}

/// A name in quotes can look like a number.
fn as_net_number(word: Word<'_>) -> Option<i64> {
    word.raw().parse().ok().filter(|_| word.is(word.raw()))
}

/// The name as KiCad shows it. No line can be broken in a name of ours.
fn full_name(written: &str) -> String {
    net_names::shown(&escapes::without_backslashes(written)).replace(char::is_control, " ")
}

/// `SDA` for `/SDA`. A net of a sheet below the top one has a further `/` in its name.
fn name_on_top_sheet<'f>(written: &str, full: &'f str) -> Option<&'f str> {
    let is_on_top_sheet = written.strip_prefix('/').is_some_and(|name| !name.contains('/'));
    full.strip_prefix('/').filter(|name| is_on_top_sheet && !name.trim().is_empty())
}

/// What the nets are called from now on, by the name that stands in the file. Two of them never get the same (A118).
pub struct NewNames(BTreeMap<NetName, Names>);

struct Names {
    in_kicad: NetName,
    ours: NetName,
}

impl NewNames {
    /// Nothing for what is no net at all.
    pub fn of(&self, written: &NetName) -> Option<NetName> {
        self.0.get(written).map(|names| names.ours.clone())
    }

    /// The patterns in KiCad's settings are written for its own names.
    pub fn rules(&self, settings: &Settings) -> Rules {
        let mut ours: BTreeMap<&NetName, Vec<&NetName>> = BTreeMap::new();
        for names in self.0.values() {
            ours.entry(&names.in_kicad).or_default().push(&names.ours);
        }
        let mut rules = settings.rules(ours.keys().copied());
        for class in &mut rules.classes {
            class.nets = class.nets.iter().filter_map(|net| ours.get(net)).flatten().copied().cloned().collect();
        }
        rules
    }
}
