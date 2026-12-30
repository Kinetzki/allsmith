use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use allsmith_electronics_model::{NetName, Point};

use crate::{field::Field, touch::What};

/// The nets of some things on a page, as far as they are drawn there.
#[derive(Default)]
pub struct Drawn {
    /// What touches each thing that belongs to them.
    touching: BTreeMap<usize, Vec<usize>>,
    /// None for what belongs to none of them.
    nets: HashMap<usize, Option<usize>>,
    named: HashMap<NetName, usize>,
}

impl Drawn {
    pub fn around(field: &Field, starts: &BTreeSet<usize>) -> Self {
        let mut drawn = Self::default();
        // Nets with the same name are one. For each net another one that it belongs to, or itself.
        let mut joined: Vec<usize> = Vec::new();
        for start in starts {
            if drawn.nets.contains_key(start) {
                continue;
            }
            let net = joined.len();
            joined.push(net);
            drawn.nets.insert(*start, Some(net));
            let mut open = vec![*start];
            while let Some(index) = open.pop() {
                let thing = field.thing(index);
                if let Some(name) = &thing.name {
                    let known = *drawn.named.entry(name.clone()).or_insert(net);
                    let (a, b) = (first_of(&joined, known), first_of(&joined, net));
                    joined[a.max(b)] = a.min(b);
                }
                let mut touching = field.touching(&thing.line);
                touching.retain(|other| *other != index);
                open.extend(touching.iter().filter(|other| drawn.nets.insert(**other, Some(net)).is_none()));
                drawn.touching.insert(index, touching);
            }
        }
        for net in drawn.nets.values_mut().flatten().chain(drawn.named.values_mut()) {
            *net = first_of(&joined, *net);
        }
        drawn
    }

    pub fn touching(&self, index: usize) -> &[usize] {
        self.touching.get(&index).map_or(&[], Vec::as_slice)
    }

    /// Of a thing that has been looked at already.
    pub fn net(&self, index: usize) -> Option<usize> {
        self.nets.get(&index).copied().flatten()
    }

    /// None if the thing belongs to none of the nets.
    pub fn net_of(&mut self, field: &Field, index: usize) -> Option<usize> {
        if let Some(known) = self.nets.get(&index) {
            return *known;
        }
        // It can still have the name of one of them.
        let (mut seen, mut open, mut found) = (HashSet::from([index]), vec![index], None);
        while let Some(index) = open.pop() {
            let thing = field.thing(index);
            if let Some(name) = &thing.name {
                found = self.named.get(name).copied();
                break;
            }
            open.extend(field.touching(&thing.line).into_iter().filter(|other| seen.insert(*other)));
        }
        self.nets.extend(seen.into_iter().map(|index| (index, found)));
        found
    }

    pub fn add(&mut self, index: usize, net: usize) {
        self.nets.insert(index, Some(net));
    }

    /// The same nets on another page, where none of them is drawn yet.
    pub fn on_other_page(self) -> Self {
        Self { touching: BTreeMap::new(), nets: HashMap::new(), ..self }
    }

    /// The first name of a net, in the order of the alphabet. None if the drawing gives it none.
    pub fn name_of(&self, net: usize) -> Option<&NetName> {
        self.named.iter().filter(|(_, other)| **other == net).map(|(name, _)| name).min()
    }

    /// What nobody needs where it is once `moving` has left: names that stand only at things that move, and wires that
    /// lead from one such thing to another, with the names on them.
    pub fn going_along(&self, field: &Field, moving: &BTreeSet<usize>) -> BTreeSet<usize> {
        let can_go = |what| matches!(what, What::Wire(_) | What::Label(_));
        let parts = self.parts(field, moving, can_go).into_iter();
        parts.filter(|part| part.places.len() > 1 || !part.has_wires).flat_map(|part| part.things).collect()
    }

    /// What is drawn only for `things`: wires that lead from one of them to another, and names and supply symbols with
    /// the wires that lead to them.
    pub fn drawn_for(&self, field: &Field, things: &BTreeSet<usize>) -> BTreeSet<usize> {
        let parts = self.parts(field, things, |what| !matches!(what, What::Pin { .. })).into_iter();
        parts.filter(|part| part.places.len() > 1 || part.has_others).flat_map(|part| part.things).collect()
    }

    /// What hangs on `things` and on nothing else that cannot go with them, each time as much as hangs together.
    fn parts(&self, field: &Field, things: &BTreeSet<usize>, can_go: impl Fn(What) -> bool) -> Vec<Part> {
        let can_go = |index: usize| can_go(field.thing(index).what);
        let mut seen = things.clone();
        let mut parts = Vec::new();
        for start in self.touching.keys().filter(|index| can_go(**index)) {
            if !seen.insert(*start) {
                continue;
            }
            let mut part = Part { things: vec![*start], ..Part::default() };
            let (mut next, mut is_held) = (0, false);
            while let Some(index) = part.things.get(next).copied() {
                next += 1;
                let is_wire = matches!(field.thing(index).what, What::Wire(_));
                part.has_wires |= is_wire;
                part.has_others |= !is_wire;
                for other in self.touching(index) {
                    if things.contains(other) {
                        part.places.extend(field.thing(*other).line.held_at(&field.thing(index).line));
                    } else if !can_go(*other) {
                        is_held = true;
                    } else if seen.insert(*other) {
                        part.things.push(*other);
                    }
                }
            }
            if !is_held {
                parts.push(part);
            }
        }
        parts
    }
}

/// Drawn things that hang together.
#[derive(Default)]
struct Part {
    things: Vec<usize>,
    /// Where they hang.
    places: BTreeSet<Point>,
    has_wires: bool,
    has_others: bool,
}

fn first_of(joined: &[usize], mut net: usize) -> usize {
    while joined[net] != net {
        net = joined[net];
    }
    net
}
