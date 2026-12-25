//! Gives a name to everything that belongs to a net but is not connected with the rest of it by wires.

use std::collections::{BTreeMap, HashMap, hash_map::Entry};

use allsmith_electronics_model::{Pin, PinKind, Point, Turn};

use super::{
    draft::{Draft, DraftWire},
    pins::{Pins, towards},
    spots::{End, Spots},
};
use crate::schematic::{
    components::Role,
    losses::{Losses, Origin},
    nets::{Effort, Joined, NetNames},
};

/// What our netlister calls something. The same name means the same net everywhere.
#[derive(PartialEq, Eq, Hash)]
enum Called<'p> {
    /// The final name of the net.
    Net(usize),
    /// A hidden supply pin has a name that no page can change (A121).
    Pin(&'p str),
}

/// A place for one more label.
#[derive(Clone, Copy)]
struct Site {
    rank: Rank,
    sheet: usize,
    at: Point,
    turn: Turn,
    origin: Origin,
}

/// The best first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    LooseEnd,
    Pin,
    WireEnd,
}

/// None when there is too much to compare. `order` is that of the pages.
pub(super) fn name<'a>(
    drafts: &mut [Draft<'a>],
    order: &[usize],
    pins: &Pins<'_, 'a>,
    names: &mut NetNames,
    effort: &mut Effort,
    losses: &mut Losses<'a>,
) -> Option<()> {
    let mut joined = Joined::default();
    let mut called: HashMap<Called, usize> = HashMap::new();
    let mut sites: Vec<(usize, Option<Site>)> = Vec::new();
    for sheet in order {
        let draft = &drafts[*sheet];
        let spots = Spots::new(draft, effort)?;
        let first = joined.add(spots.len());
        let mut starts = vec![None; spots.runs.len()];
        for (item, spot) in (first..).zip(0..spots.len()) {
            for run in spots.runs_at(spot) {
                joined.join(*starts[run].get_or_insert(item), item);
            }
            for end in spots.ends(spot) {
                let name = match end {
                    End::Wire(_) => None,
                    End::Label(label) => Some(Called::Net(draft.labels[label].net)),
                    End::Pin(pin) => called_by_pin(pins, draft.pins[pin].index, names),
                };
                match name.map(|name| called.entry(name)) {
                    Some(Entry::Occupied(other)) => joined.join(*other.get(), item),
                    Some(Entry::Vacant(place)) => {
                        place.insert(item);
                    }
                    None => {}
                }
            }
            let net = spots.ends(spot).next().map_or(0, |end| draft.net(end));
            sites.push((net, site(draft, &spots, spot, *sheet, pins)));
        }
    }
    let mut pieces: BTreeMap<(usize, usize), Option<Site>> = BTreeMap::new();
    for (item, (net, site)) in sites.into_iter().enumerate() {
        let best = pieces.entry((net, joined.first(item))).or_default();
        if let Some(site) = site
            && best.is_none_or(|best| site.rank < best.rank)
        {
            *best = Some(site);
        }
    }
    let pieces: Vec<_> = pieces.into_iter().collect();
    let first_pins = pins.first_of_nets();
    for pieces in pieces.chunk_by(|((a, _), _), ((b, _), _)| a == b).filter(|pieces| pieces.len() > 1) {
        let net = pieces[0].0.0;
        let named = called.get(&Called::Net(net)).map(|item| joined.first(*item));
        if names.get(net).is_none()
            && let Some((reference, number)) = first_pins.get(&net)
        {
            names.call_after_pin(net, reference, number);
        }
        for site in pieces.iter().filter(|((_, piece), _)| Some(*piece) != named).filter_map(|(_, site)| *site) {
            drafts[site.sheet].add_label(net, site.at, site.turn, site.origin, names, losses);
        }
    }
    Some(())
}

/// What our netlister calls a pin by itself.
fn called_by_pin<'p>(pins: &Pins<'p, '_>, pin: usize, names: &NetNames) -> Option<Called<'p>> {
    let symbol = pins.symbol(pin);
    let this = pins.all[pin].pin;
    let net = pins.nets[pin];
    match &symbol.role {
        Role::Supply(_) => {
            let is_naming = symbol.part.naming_pin().is_some_and(|naming| std::ptr::eq(naming, this));
            is_naming.then_some(Called::Net(net))
        }
        Role::Unit { .. } => {
            let name = supply_net(this)?;
            let is_chosen = names.get(net).is_some_and(|chosen| chosen.name.as_str() == name);
            Some(if is_chosen { Called::Net(net) } else { Called::Pin(name) })
        }
    }
}

/// The net of a hidden supply pin, as our netlister has it.
fn supply_net(pin: &Pin) -> Option<&str> {
    let can_name = !pin.name.trim().is_empty() && !pin.name.contains(char::is_control);
    (pin.hidden && pin.kind == PinKind::PowerInput && can_name).then_some(&pin.name)
}

fn site(draft: &Draft<'_>, spots: &Spots, spot: usize, sheet: usize, pins: &Pins<'_, '_>) -> Option<Site> {
    let at = spots.at(spot);
    let pin = spots.ends(spot).find_map(|end| if let End::Pin(pin) = end { Some(draft.pins[pin].index) } else { None });
    if let Some(pin) = pin {
        let origin = pins.symbol(pin).placed.origin;
        return Some(Site { rank: Rank::Pin, sheet, at, turn: pins.outwards(pin), origin });
    }
    let wire = spots.ends(spot).find_map(|end| if let End::Wire(wire) = end { Some(wire) } else { None })?;
    let is_loose = spots.ends(spot).count() == 1 && spots.runs_at(spot).count() == 1;
    let rank = if is_loose { Rank::LooseEnd } else { Rank::WireEnd };
    let DraftWire { wire, origin, .. } = draft.wires[wire];
    let other = if wire.from == at { wire.to } else { wire.from };
    Some(Site { rank, sheet, at, turn: towards(at - other), origin })
}
