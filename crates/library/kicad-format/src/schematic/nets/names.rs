//! Joins what KiCad connects because of names: on a sheet, between a sheet and those in it, and everywhere.

use std::{
    cmp::Reverse,
    collections::{HashMap, HashSet, hash_map::Entry},
    rc::Rc,
};

use super::{
    everywhere::Everywhere,
    joined::Joined,
    members::{BusReader, Members},
    web::Web,
    written::{Name, Strength, Written, written},
};
use crate::{
    KicadError,
    schematic::{components::Standing, losses::Losses, tree::Tree},
};

/// Where names meet.
#[derive(Debug, PartialEq, Eq, Hash)]
enum Meeting {
    OnSheet(usize, Rc<str>),
    /// The pins of a sheet and the hierarchical labels in it.
    Way(usize, Rc<str>),
    /// The same for each net of a bus.
    WayOfBus(usize, Rc<str>, usize),
}

struct Meetings<'j> {
    joined: &'j mut Joined,
    items: HashMap<Meeting, usize>,
    /// Where nets of different sheets meet, for later.
    ways: Vec<(Meeting, usize)>,
}

impl Meetings<'_> {
    fn meet(&mut self, meeting: Meeting, item: usize) {
        match self.items.entry(meeting) {
            Entry::Occupied(other) => self.joined.join(*other.get(), item),
            Entry::Vacant(place) => {
                place.insert(item);
            }
        }
    }
}

/// Joins everything of the same net, and returns the names of all nets. `order` is that of the pages.
pub(super) fn join<'a>(
    web: &mut Web<'_>,
    tree: &Tree<'a>,
    standing: &[Standing<'a>],
    order: &[usize],
    losses: &mut Losses<'a>,
) -> Result<Vec<Name>, KicadError> {
    let mut written = written(web, tree, standing, losses);
    let mut buses = BusReader::new(tree.bus_aliases());
    for name in &mut written {
        name.piece = web.joined.first(name.name.item);
        // A pin always belongs to a single net.
        if matches!(name.name.strength, Strength::Plain(_) | Strength::Global) {
            let error = |reason: String| tree.error_on(name.name.sheet, name.name.origin.line, reason);
            name.bus = buses.read(&name.name.text).map_err(|too_many| error(too_many.reason()))?;
        }
    }
    // The first name of a piece says whether it is a net or a bus, and which.
    written.sort_by(|a, b| {
        let key = |written: &Written| (written.piece, Reverse(written.name.strength), written.name.is_like_a_pad());
        key(a).cmp(&key(b)).then_with(|| a.name.text.cmp(&b.name.text))
    });
    let pieces: Vec<_> = written.chunk_by(|a, b| a.piece == b.piece).collect();
    let rivals = Rivals::new(&pieces);
    let mut names = Vec::new();
    let mut meetings = Meetings { joined: &mut web.joined, items: HashMap::new(), ways: Vec::new() };
    for piece in pieces {
        let holds = |name: &Written| {
            let is_first = std::ptr::eq(name, &raw const piece[0]);
            !name.name.strength.is_of_sheet_pin() || (is_first && rivals.has_none(name))
        };
        match &piece[0].bus {
            None => join_net(piece, holds, &mut meetings, &mut names),
            Some(bus) => join_bus(piece, bus, holds, &mut meetings, &mut names),
        }
    }
    let everywhere = Everywhere::new(meetings.joined, &mut names, tree, order);
    for (way, item) in std::mem::take(&mut meetings.ways) {
        meetings.meet(way, item);
    }
    everywhere.join(meetings.joined, tree, losses);
    Ok(names)
}

/// What else on a sheet is called like something that only the pins of sheets name.
///
/// KiCad lets the name of such a pin hold on the sheet around it, but only as long as nothing else has that name.
struct Rivals(HashMap<(usize, Rc<str>), usize>);

impl Rivals {
    fn new(pieces: &[&[Written]]) -> Self {
        let mut counts = HashMap::new();
        for first in pieces.iter().map(|piece| &piece[0]).filter(|first| first.name.strength.is_of_sheet_pin()) {
            counts.extend(Self::names(first).map(|name| (name, 0)));
        }
        let mut count = |name: (usize, Rc<str>)| {
            if let Some(count) = counts.get_mut(&name) {
                *count += 1;
            }
        };
        let mut pins = HashSet::new();
        for piece in pieces {
            let first = &piece[0];
            // Two pins of the same name at one sheet lead to the same label.
            let is_second = first.name.strength.is_of_sheet_pin()
                && first.way.is_some_and(|way| !pins.insert((way, Rc::clone(&first.name.text))));
            if !is_second {
                Self::names(first).for_each(&mut count);
            }
            for label in piece.iter().filter(|name| !name.name.strength.is_of_sheet_pin()) {
                let members = label.bus.iter().flat_map(|bus| &bus.all);
                members.map(|member| (label.name.sheet, Rc::clone(&member.name))).for_each(&mut count);
            }
        }
        Self(counts)
    }

    /// The name itself and, for numbered nets, the same whatever the numbers are.
    fn names(of: &Written) -> impl Iterator<Item = (usize, Rc<str>)> {
        let is_vector = of.bus.as_ref().is_some_and(|bus| bus.is_vector);
        let prefix = of.name.text.split_once('[').filter(|_| is_vector).map(|(prefix, _)| format!("{prefix}[]").into());
        [Some(Rc::clone(&of.name.text)), prefix].into_iter().flatten().map(|name| (of.name.sheet, name))
    }

    fn has_none(&self, first: &Written) -> bool {
        Self::names(first).all(|name| self.0.get(&name) == Some(&1))
    }
}

fn join_net(piece: &[Written], holds: impl Fn(&Written) -> bool, meetings: &mut Meetings<'_>, names: &mut Vec<Name>) {
    for written in piece.iter().filter(|name| name.bus.is_none()) {
        let Written { name, way, .. } = written;
        let text = || Rc::clone(&name.text);
        if holds(written) {
            meetings.meet(Meeting::OnSheet(name.sheet, text()), name.item);
        }
        if let Some(way) = way {
            meetings.ways.push((Meeting::Way(*way, text()), name.item));
        }
        names.push(name.clone());
    }
}

/// Every net of a bus is an item of its own, and each name of the bus has a name for each of them.
fn join_bus(
    piece: &[Written],
    bus: &Members,
    holds: impl Fn(&Written) -> bool,
    meetings: &mut Meetings<'_>,
    names: &mut Vec<Name>,
) {
    let first = meetings.joined.add(bus.all.len());
    for written in piece {
        let Written { name, way, bus: Some(other), .. } = written else { continue };
        let holds = holds(written);
        let is_alike = other.is_vector == bus.is_vector;
        let strength = match name.strength {
            Strength::Plain(kind) => Strength::OfBus(kind),
            _ => Strength::OfGlobalBus,
        };
        for (place, member) in other.all.iter().enumerate() {
            let Some(item) = bus.like(member).map(|place| first + place) else { continue };
            if let Some(way) = way {
                meetings.ways.push((Meeting::WayOfBus(*way, Rc::clone(&name.text), place), item));
            }
            // Of numbered nets and a group on one bus, only those of the first kind have names there.
            if !is_alike {
                continue;
            }
            if holds {
                meetings.meet(Meeting::OnSheet(name.sheet, Rc::clone(&member.name)), item);
            }
            names.push(Name { item, strength, text: Rc::clone(&member.name), is_shown: false, ..*name });
        }
    }
}
