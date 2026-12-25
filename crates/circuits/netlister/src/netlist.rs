use std::{
    cmp::Ordering,
    collections::{BTreeMap, HashMap, HashSet, hash_map::Entry},
};

use allsmith_electronics_model::{ComponentId, NetName, Page, PageId, Point, WireId};
use allsmith_electronics_state::{Meeting, Net, NetPin, Netlist, SplitPin};

use crate::{
    drawing::{End, Place, What},
    joined::Joined,
    names::{FreeNames, Rank, Strength, automatic, rank},
    pins::ComponentPin,
    wiring::Wiring,
};

/// A name where it stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Sign<'a> {
    /// The same for all that are connected by wires.
    piece: usize,
    name: &'a str,
    place: Place,
    strength: Strength,
}

/// Everything that belongs to one net.
#[derive(Default)]
struct Group<'a> {
    name: Option<Rank<'a>>,
    pins: Vec<ComponentPin<'a>>,
    /// Pins of marks such as PWR_FLAG.
    marks: usize,
    wires: Vec<WireId>,
}

pub fn netlist<'a>(pages: &[&Page], pins: &[ComponentPin<'a>], wiring: Wiring<'_, 'a>) -> Netlist {
    let Wiring { ends, mut joined, dots } = wiring;
    let signs = signs(&ends, &mut joined);
    let groups = groups(&ends, &signs, pins, &mut joined);

    let mut dots_of_pages: BTreeMap<PageId, Vec<Point>> = BTreeMap::new();
    for (page, at) in dots {
        dots_of_pages.entry(pages[page].id).or_default().push(at);
    }
    let meetings = meetings(signs, |piece| groups[&joined.first(piece)].name, pages);
    let (nets, split_pins) = nets(groups.into_values(), pages);
    let mut netlist = Netlist::new(nets, meetings, dots_of_pages);
    netlist.split_pins = split_pins;
    netlist
}

fn signs<'a>(ends: &[&[End<'a>]], joined: &mut Joined) -> Vec<Sign<'a>> {
    let mut signs = Vec::new();
    for (index, ends) in ends.iter().enumerate() {
        for end in *ends {
            if let What::Name(strength, name) = end.what {
                signs.push(Sign { piece: joined.first(index), name, place: end.place, strength });
            }
        }
    }
    signs
}

/// The same name means the same net everywhere (D41).
fn groups<'a>(
    ends: &[&[End<'a>]],
    signs: &[Sign<'a>],
    pins: &[ComponentPin<'a>],
    joined: &mut Joined,
) -> BTreeMap<usize, Group<'a>> {
    let mut names: BTreeMap<&str, (Strength, usize)> = BTreeMap::new();
    for sign in signs {
        let (strongest, first) = names.entry(sign.name).or_insert((sign.strength, sign.piece));
        *strongest = sign.strength.min(*strongest);
        joined.join(sign.piece, *first);
    }
    let mut groups: BTreeMap<usize, Group> = BTreeMap::new();
    for (name, (strength, piece)) in names {
        let group = groups.entry(joined.first(piece)).or_default();
        let rank = rank(strength, name);
        group.name = Some(group.name.map_or(rank, |best| best.min(rank)));
    }
    for (index, ends) in ends.iter().enumerate() {
        let group = groups.entry(joined.first(index)).or_default();
        for end in *ends {
            match end.what {
                What::Pin(pin) => group.pins.push(pins[pin]),
                What::Mark => group.marks += 1,
                What::Wire(id) => group.wires.push(id),
                What::Name(..) | What::WireEnd => {}
            }
        }
    }
    groups
}

/// One for each name besides that of the net, on each piece where wires connect several.
fn meetings<'a>(
    mut signs: Vec<Sign<'a>>,
    mut net_of: impl FnMut(usize) -> Option<Rank<'a>>,
    pages: &[&Page],
) -> Vec<Meeting> {
    signs.sort_unstable();
    signs.dedup_by_key(|sign| (sign.piece, sign.name));
    let mut meetings = Vec::new();
    for signs in signs.chunk_by(|a, b| a.piece == b.piece).filter(|signs| signs.len() > 1) {
        let Some((_, _, net)) = net_of(signs[0].piece) else { continue };
        meetings.extend(signs.iter().filter(|sign| sign.name != net).map(|sign| Meeting {
            names: [net.into(), sign.name.into()],
            page: pages[sign.place.0].id,
            at: sign.place.1,
        }));
    }
    meetings
}

/// A net before its pins are listed.
struct Draft<'a> {
    name: String,
    /// The pin after which it is called, unless somebody gave it a name.
    first: Option<ComponentPin<'a>>,
    group: Group<'a>,
}

impl<'a> Draft<'a> {
    /// None if nothing is connected.
    fn new(group: Group<'a>) -> Option<Self> {
        if let Some((_, _, name)) = group.name {
            return Some(Self { name: name.to_owned(), first: None, group });
        }
        let count = group.pins.len() + group.marks;
        if count < 2 && group.wires.is_empty() {
            return None;
        }
        let is_open = count == 1 || group.pins.iter().any(ComponentPin::is_unused);
        let (name, first) = automatic(&group.pins, is_open)?;
        Some(Self { name, first: Some(*first), group })
    }

    fn order(&self, other: &Self) -> Ordering {
        let by_name = (self.first.is_some(), &self.name).cmp(&(other.first.is_some(), &other.name));
        by_name.then_with(|| match (&self.first, &other.first) {
            (Some(pin), Some(other)) => pin.order(other),
            _ => Ordering::Equal,
        })
    }
}

/// Nets with a given name come first, and they keep it. A pin that is drawn in several places is one pad: it belongs to
/// the first of its nets and is noted for each of the others. Wires that lead only to such pins are no net of their own.
fn nets<'a>(groups: impl Iterator<Item = Group<'a>>, pages: &[&Page]) -> (Vec<Net>, Vec<SplitPin>) {
    let mut drafts: Vec<Draft> = groups.filter_map(Draft::new).collect();
    drafts.sort_by(Draft::order);
    let mut names = FreeNames::default();
    let (mut nets, mut split_pins) = (Vec::<Net>::new(), Vec::new());
    // The net of each pin, and where the pin stands there.
    let mut listed: HashMap<(ComponentId, &str), (usize, Option<Place>)> = HashMap::new();
    for Draft { name, first, mut group } in drafts {
        let is_named = first.is_none();
        group.pins.sort_unstable_by(ComponentPin::order);
        let pins: Vec<ComponentPin> = first.into_iter().chain(group.pins).collect();
        let known: Option<Vec<usize>> = pins.iter().map(|pin| Some(listed.get(&pin.key())?.0)).collect();
        let net = match known.as_deref() {
            Some([net, ..]) if !is_named => *net,
            _ => {
                let name = NetName::new(&names.take(name));
                nets.push(Net { name, is_named, pins: Vec::new(), wires: Vec::new() });
                nets.len() - 1
            }
        };
        nets[net].wires.extend(group.wires);
        let mut noted = HashSet::new();
        for pin in pins {
            let net_pin = NetPin { component: pin.component.id, number: pin.number.to_owned() };
            match listed.entry(pin.key()) {
                Entry::Vacant(entry) => {
                    entry.insert((net, pin.place()));
                    nets[net].pins.push(net_pin);
                }
                Entry::Occupied(entry) => {
                    let (other, place) = *entry.get();
                    // A unit on no page has no place, so that of the other one has to do.
                    if other != net
                        && let Some((page, at)) = pin.place().or(place)
                        && noted.insert(pin.key())
                    {
                        let nets = [other, net].map(|net| nets[net].name.clone());
                        split_pins.push(SplitPin { pin: net_pin, nets, page: pages[page].id, at });
                    }
                }
            }
        }
    }
    nets.iter_mut().for_each(|net| net.wires.sort_unstable());
    (nets, split_pins)
}
