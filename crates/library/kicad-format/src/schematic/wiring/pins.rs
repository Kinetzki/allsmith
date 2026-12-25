//! What a pin says about itself: which net it belongs to (A182), or that it is meant to stay unconnected.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use allsmith_electronics_model::{Frame, Length, PinUse, Point, SymbolId, Turn, limits::MAX_DISTANCE};

use super::{
    Use,
    draft::{Draft, DraftWire},
    spots::{End, Spots},
};
use crate::schematic::{
    components::{Role, Standing},
    losses::{Losses, Origin},
    nets::{Effort, PlacedPin},
};

/// The pins of all symbols, sheet after sheet.
pub(super) struct Pins<'p, 'a> {
    pub all: &'p [PlacedPin<'p>],
    /// The net of each.
    pub nets: Vec<usize>,
    pub standing: &'p [Standing<'a>],
    /// Of the components.
    pub references: &'p [&'p str],
}

/// The index of a component, and the number of one of its pins.
type Key<'p> = (usize, &'p str);

/// The pins that are left open on purpose.
pub(super) type Unused<'p> = BTreeSet<Key<'p>>;

impl<'p, 'a> Pins<'p, 'a> {
    pub fn symbol(&self, pin: usize) -> &'p Standing<'a> {
        &self.standing[self.all[pin].owner]
    }

    /// None for the pin of a supply symbol.
    fn key(&self, pin: usize) -> Option<Key<'p>> {
        match self.symbol(pin).role {
            Role::Unit { component, .. } => Some((component, self.all[pin].pin.number.as_str())),
            Role::Supply(_) => None,
        }
    }

    /// The reference and number of the first pin of each net.
    pub fn first_of_nets(&self) -> HashMap<usize, (&'p str, &'p str)> {
        let mut first = HashMap::new();
        for (pin, net) in self.nets.iter().enumerate() {
            if let Some((component, number)) = self.key(pin) {
                let name = (self.references[component], number);
                first.entry(*net).and_modify(|known: &mut (&str, &str)| *known = name.min(*known)).or_insert(name);
            }
        }
        first
    }

    /// Those on which nothing but one unused pin lies.
    pub fn nets_of_one(&self, unused: &Unused<'_>) -> HashSet<usize> {
        let mut nets: HashMap<usize, Option<Key>> = HashMap::new();
        for (pin, net) in self.nets.iter().enumerate() {
            let key = self.key(pin).filter(|key| unused.contains(key));
            nets.entry(*net).and_modify(|known| *known = known.filter(|known| Some(*known) == key)).or_insert(key);
        }
        nets.into_iter().filter(|(_, key)| key.is_some()).map(|(net, _)| net).collect()
    }

    /// Where a wire leads that comes straight out of the pin.
    pub fn outwards(&self, pin: usize) -> Turn {
        let placed = self.symbol(pin).placed;
        let out = Frame::new(Point::ORIGIN, (self.all[pin].pin.turn + Turn::Half).into()).point(Point::nm(1_000, 0));
        towards(Frame::on_page(Point::ORIGIN, placed.turn, placed.is_mirrored).point(out))
    }

    /// The pins that have their number for themselves, in all units of their symbol.
    fn single_numbers(&self) -> HashSet<(SymbolId, &'p str)> {
        let mut parts = HashSet::new();
        let mut count: HashMap<_, usize> = HashMap::new();
        for symbol in self.standing.iter().filter(|symbol| parts.insert(symbol.part.id)) {
            for pin in symbol.part.pins() {
                *count.entry((symbol.part.id, pin.number.as_str())).or_default() += 1;
            }
        }
        count.into_iter().filter(|(_, count)| *count == 1).map(|(key, _)| key).collect()
    }
}

/// The quarter that is nearest to this direction.
pub(super) fn towards(way: Point) -> Turn {
    match (way.x.abs() >= way.y.abs(), way.x >= 0, way.y >= 0) {
        (true, true, _) => Turn::None,
        (true, false, _) => Turn::Half,
        (false, _, true) => Turn::Quarter,
        (false, _, false) => Turn::ThreeQuarters,
    }
}

/// None when there is too much to compare.
pub(super) fn uses(
    drafts: &mut [Draft<'_>],
    pins: &Pins<'_, '_>,
    unused: &Unused<'_>,
    effort: &mut Effort,
) -> Option<Vec<Use>> {
    let single = pins.single_numbers();
    let mut uses: Vec<Use> = unused.iter().map(|key| new_use(*key, PinUse::Unused)).collect();
    for draft in drafts {
        let can_say = |pin: usize| {
            let key = pins.key(pin).filter(|key| !unused.contains(key))?;
            let is_plain = !pins.all[pin].pin.hidden && single.contains(&(pins.symbol(pin).part.id, key.1));
            is_plain.then_some(key)
        };
        let named = named(draft, pins, can_say, effort)?;
        uses.extend(named);
    }
    Some(uses)
}

fn new_use((component, number): Key<'_>, usage: PinUse) -> Use {
    Use { component, number: number.to_owned(), usage }
}

/// The pins that carry a mark that they are unused, or a wire to one that leads nowhere else. It can also stand where
/// the wire leaves the sheet.
pub(super) fn unused<'p, 'a>(drafts: &[Draft<'a>], pins: &Pins<'p, 'a>, losses: &mut Losses<'a>) -> Unused<'p> {
    let mut of_nets: HashMap<usize, Vec<usize>> = HashMap::new();
    for pin in (0..pins.all.len()).filter(|pin| pins.key(*pin).is_some()) {
        of_nets.entry(pins.nets[pin]).or_default().push(pin);
    }
    let mut marked: BTreeMap<usize, (&'a str, Origin)> = BTreeMap::new();
    for draft in drafts {
        let file = draft.file;
        let mut here: Vec<_> = draft.all_pins.clone().map(|pin| (pins.all[pin].at, pin)).collect();
        here.retain(|(_, pin)| pins.key(*pin).is_some());
        here.sort_unstable();
        let ends = |wire: &DraftWire| [(wire.wire.from, wire.net), (wire.wire.to, wire.net)];
        let wires: HashMap<Point, usize> = draft.wires.iter().flat_map(ends).collect();
        for mark in &file.unused {
            let first = here.partition_point(|(at, _)| *at < mark.at);
            let at_mark = here[first..].iter().take_while(|(at, _)| *at == mark.at).map(|(_, pin)| *pin);
            let mut at_mark: Vec<usize> = at_mark.collect();
            let open = draft.open.get(&mark.at);
            if at_mark.is_empty()
                && let Some(net) = open.or_else(|| wires.get(&(mark.at + draft.shift)))
                && let Some([pin]) = of_nets.get(net).map(Vec::as_slice)
            {
                at_mark.push(*pin);
            }
            if at_mark.is_empty() && open.is_none() {
                losses.add(&file.name, "marks for unused pins that belong to no single pin", mark.origin);
            }
            marked.extend(at_mark.into_iter().map(|pin| (pin, (file.name.as_str(), mark.origin))));
        }
    }
    // Our model has one word for all pins with the same number.
    let is_other = |pin: &usize| !marked.contains_key(pin);
    let others: BTreeSet<Key> = (0..pins.all.len()).filter(is_other).filter_map(|pin| pins.key(pin)).collect();
    let mut unused = BTreeSet::new();
    for (pin, (file, origin)) in marked {
        match pins.key(pin) {
            Some(key) if !others.contains(&key) => {
                unused.insert(key);
            }
            _ => losses.add(file, "marks for unused pins whose number has a second pin", origin),
        }
    }
    unused
}

/// Takes the wires from the draft that lead from a pin straight to a name and nowhere else.
fn named<'p>(
    draft: &mut Draft<'_>,
    pins: &Pins<'p, '_>,
    can_say: impl Fn(usize) -> Option<Key<'p>>,
    effort: &mut Effort,
) -> Option<Vec<Use>> {
    let spots = Spots::new(draft, effort)?;
    let mut uses = Vec::new();
    let (mut wires, mut labels) = (HashSet::new(), HashSet::new());
    for pin in &draft.pins {
        let Some(key) = can_say(pin.index) else { continue };
        let Some(wire) = spots.only_wire_at(pin.at, |end| matches!(end, End::Pin(_))) else { continue };
        let line = draft.wires[wire].wire;
        let far = if line.from == pin.at { line.to } else { line.from };
        let way = far - pin.at;
        let length = Length::from_nm(way.x.abs() + way.y.abs());
        let is_straight = (way.x == 0 || way.y == 0) && towards(way) == pins.outwards(pin.index);
        if is_straight
            && length <= MAX_DISTANCE
            && spots.only_wire_at(far, |end| matches!(end, End::Label(_))) == Some(wire)
            && let Some(End::Label(label)) = spots.find(far).and_then(|spot| spots.ends(spot).last())
        {
            uses.push(new_use(key, PinUse::Net { net: draft.labels[label].label.net.clone(), length }));
            wires.insert(wire);
            labels.insert(label);
        }
    }
    retain(&mut draft.wires, |index| !wires.contains(&index));
    retain(&mut draft.labels, |index| !labels.contains(&index));
    Some(uses)
}

fn retain<T>(items: &mut Vec<T>, stays: impl Fn(usize) -> bool) {
    let mut index = 0;
    items.retain(|_| {
        index += 1;
        stays(index - 1)
    });
}
