//! What each net is called (A153).

use std::{
    cmp::Reverse,
    collections::{HashMap, HashSet, hash_map::Entry},
    rc::Rc,
};

use allsmith_electronics_model::{NetName, limits::MAX_TEXT_CHARS};

use super::{
    joined::Joined,
    written::{Name, Strength},
};
use crate::schematic::tree::Tree;

/// For the number behind a name that is taken.
const RESERVED_CHARS: usize = 20;

/// The names of all nets that have one. A net goes by its first item.
pub(in crate::schematic) struct NetNames {
    by_net: HashMap<usize, Chosen>,
    taken: HashSet<String>,
    /// The last one that was put behind each name.
    numbers: HashMap<String, u32>,
}

pub(in crate::schematic) struct Chosen {
    pub name: NetName,
    /// As it stands in the schematic. It differs when several nets are called the same.
    pub written: Rc<str>,
    /// What KiCad calls it, with the sheets on the way to it, such as `/Amplifier/out`.
    pub path: String,
}

/// The best name of a net.
struct Best {
    net: usize,
    name: Name,
}

impl NetNames {
    /// `pages` are the names of the pages, by sheet. `order` is that of the pages.
    pub(super) fn new(joined: &mut Joined, names: &[Name], tree: &Tree<'_>, pages: &[String], order: &[usize]) -> Self {
        join_same(joined, names, tree);
        let mut best = best(joined, names, tree);
        let mut place = vec![0; order.len()];
        order.iter().enumerate().for_each(|(at, sheet)| place[*sheet] = at);
        best.sort_by(|a, b| {
            let key = |best: &Best| (Reverse(best.name.strength), place[best.name.sheet]);
            a.name.text.cmp(&b.name.text).then_with(|| key(a).cmp(&key(b))).then_with(|| a.net.cmp(&b.net))
        });
        let path = |name: &Name| {
            let sheets = if name.strength.holds_everywhere() { None } else { Some(&tree.sheets[name.sheet].names) };
            let sheets = sheets.map(|names| names.iter().map(|name| format!("/{name}")).collect::<String>() + "/");
            sheets.unwrap_or_default() + &name.text
        };
        let mut names_of_nets = Self { by_net: HashMap::new(), taken: HashSet::new(), numbers: HashMap::new() };
        // A hidden supply pin always names its net, so no other net can be called like it.
        let hidden = names.iter().filter(|name| name.strength == Strength::HiddenPin);
        let hidden: HashMap<&str, usize> = hidden.map(|name| (&*name.text, joined.first(name.item))).collect();
        names_of_nets.taken.extend(hidden.keys().map(|name| allowed(name)));
        let has_several_tops = tree.sheets.iter().filter(|sheet| sheet.parent.is_none()).count() > 1;
        let is_from_top = |name: &Name| {
            let is_top = tree.sheets[name.sheet].parent.is_none();
            name.strength.holds_everywhere() || (is_top && !has_several_tops)
        };
        let mut others = Vec::new();
        for same in best.chunk_by(|a, b| a.name.text == b.name.text) {
            let owner = hidden.get(&*same[0].name.text).copied();
            let keeps = |best: &&Best| match owner {
                Some(owner) => best.net == owner,
                None => same.len() == 1 || is_from_top(&best.name),
            };
            let keeper = same.iter().find(keeps).map(|best| best.net);
            for best in same {
                if keeper == Some(best.net) {
                    names_of_nets.add(best, &best.name.text, owner.is_none(), path(&best.name));
                } else {
                    others.push(best);
                }
            }
        }
        for best in others {
            let (page, text) = (&pages[best.name.sheet], &best.name.text);
            let longer = if is_from_top(&best.name) { text.to_string() } else { format!("{page}/{text}") };
            names_of_nets.add(best, &longer, true, path(&best.name));
        }
        names_of_nets
    }

    fn add(&mut self, best: &Best, text: &str, is_new: bool, path: String) {
        let name = if is_new { self.free(allowed(text)) } else { allowed(text) };
        let written = Rc::clone(&best.name.text);
        self.by_net.insert(best.net, Chosen { name: NetName::new(&name), written, path });
    }

    fn free(&mut self, name: String) -> String {
        if self.taken.insert(name.clone()) {
            return name;
        }
        let name: String = name.chars().take(MAX_TEXT_CHARS - RESERVED_CHARS).collect();
        let number = self.numbers.entry(name.clone()).or_insert(1);
        loop {
            *number += 1;
            let free = format!("{name}_{number}");
            if self.taken.insert(free.clone()) {
                return free;
            }
        }
    }

    pub fn get(&self, net: usize) -> Option<&Chosen> {
        self.by_net.get(&net)
    }

    /// Gives a net without a name the one that KiCad makes up after a pin.
    pub fn call_after_pin(&mut self, net: usize, reference: &str, number: &str) {
        let written = format!("Net-({reference}-Pad{number})");
        let name = NetName::new(&self.free(allowed(&written)));
        self.by_net.insert(net, Chosen { name, path: written.clone(), written: written.into() });
    }
}

/// The best name of each net, by net.
///
/// The strongest wins, and of several the one of the highest sheet. KiCad only takes a name that looks as if it had
/// been made up after a pad when there is no other, and the first by the alphabet when nothing else decides.
fn best(joined: &mut Joined, names: &[Name], tree: &Tree<'_>) -> Vec<Best> {
    let mut sorted: Vec<_> = names.iter().map(|name| (joined.first(name.item), name)).collect();
    let key = |name: &Name| {
        let sheet = &tree.sheets[name.sheet];
        let path = if name.strength.holds_everywhere() { None } else { Some(&sheet.names) };
        (Reverse(name.strength), path.map(Vec::len), name.is_like_a_pad(), path)
    };
    sorted.sort_by(|(a_net, a), (b_net, b)| {
        a_net.cmp(b_net).then_with(|| key(a).cmp(&key(b))).then_with(|| a.text.cmp(&b.text))
    });
    sorted.dedup_by_key(|(net, _)| *net);
    sorted.into_iter().map(|(net, name)| Best { net, name: name.clone() }).collect()
}

/// KiCad tells nets apart by their names. So where two sheets within the same one are called the same, their nets of
/// the same name are one.
fn join_same(joined: &mut Joined, names: &[Name], tree: &Tree<'_>) {
    let mut nets = HashMap::new();
    for Best { net, name } in best(joined, names, tree) {
        if name.strength.holds_everywhere() || name.strength.is_of_sheet_pin() {
            continue;
        }
        match nets.entry((&tree.sheets[name.sheet].names, name.text)) {
            Entry::Occupied(other) => joined.join(*other.get(), net),
            Entry::Vacant(place) => {
                place.insert(net);
            }
        }
    }
}

/// Without what our model does not allow in a name.
fn allowed(name: &str) -> String {
    name.chars().take(MAX_TEXT_CHARS).collect()
}
