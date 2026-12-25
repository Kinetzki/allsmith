//! Ends of wires that something holds in KiCad that we do not have: the short line to a bus, or a mark that nothing
//! follows here.

use std::collections::BTreeSet;

use allsmith_electronics_model::Point;

use super::{
    draft::{Draft, DraftWire},
    pins::{Pins, Unused, towards},
    spots::{End, Spots},
};
use crate::schematic::{
    losses::Losses,
    nets::{Effort, NetNames},
};

/// Such an end gets the name of its net, which shows where it leads. A wire that has nothing but an unused pin at its
/// other end says no more than that pin, and is left out. None when there is too much to compare.
pub(super) fn tie<'a>(
    drafts: &mut [Draft<'a>],
    pins: &Pins<'_, 'a>,
    unused: &Unused<'_>,
    names: &mut NetNames,
    effort: &mut Effort,
    losses: &mut Losses<'a>,
) -> Option<()> {
    let first_pins = pins.first_of_nets();
    let alone = pins.nets_of_one(unused);
    for draft in drafts {
        let held = held(draft);
        if held.is_empty() {
            continue;
        }
        let spots = Spots::new(draft, effort)?;
        let ends: Vec<(Point, DraftWire)> =
            held.into_iter().filter_map(|at| Some((at, draft.wires[loose_wire(&spots, at)?]))).collect();
        let mut without_use = BTreeSet::new();
        for (at, DraftWire { wire, net, origin }) in ends {
            if names.get(net).is_none() {
                if alone.contains(&net) {
                    without_use.insert(net);
                    continue;
                }
                let Some((reference, number)) = first_pins.get(&net) else { continue };
                names.call_after_pin(net, reference, number);
            }
            let other = if wire.from == at { wire.to } else { wire.from };
            draft.add_label(net, at, towards(at - other), origin, names, losses);
        }
        draft.wires.retain(|wire| !without_use.contains(&wire.net));
    }
    Some(())
}

/// The places on a page where the end of a wire is no mistake.
fn held(draft: &Draft<'_>) -> BTreeSet<Point> {
    let entries = draft.file.entries.iter().flat_map(|entry| [entry.from, entry.to]);
    let marks = draft.file.unused.iter().map(|mark| mark.at);
    entries.chain(marks).map(|at| at + draft.shift).collect()
}

/// The wire that ends here, if it meets nothing.
fn loose_wire(spots: &Spots, at: Point) -> Option<usize> {
    let spot = spots.find(at)?;
    let mut ends = spots.ends(spot);
    let (Some(End::Wire(wire)), None) = (ends.next(), ends.next()) else { return None };
    let run = spots.runs.of_lines[wire]?;
    (spots.runs_at(spot).count() == 1 && !spots.runs.passes(run, at)).then_some(wire)
}
