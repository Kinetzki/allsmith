//! Which chip a capacitor between two supplies belongs to. Its nets do not tell, since every chip is on them. On KiCad's
//! demo boards the chip that is drawn next to it is the right one in 94 of 166 cases, by chance it is one in four.

use std::{cmp::Ordering, collections::BTreeMap};

use allsmith_electronics_model::{Circuit, NetName, PageId, Point};
use allsmith_electronics_state::{FootprintOwner, PlacedFootprint};

use crate::{
    parts::{Part, is_chip},
    pulls::{Member, Pull, pads_by_net},
};

/// A net with so many components counts as a supply.
const SUPPLY: usize = 4;
/// More than any net, because a capacitor helps only next to its pin.
const WEIGHT: f64 = 1.5;

struct Chip<'a> {
    /// The component's number among the parts, unless it stays where it is.
    part: Option<usize>,
    /// The pads of each net: for one that moves only their number counts.
    pads: BTreeMap<&'a NetName, Vec<Point>>,
    drawn: Vec<(PageId, Point)>,
}

pub fn serving(
    parts: &[Part],
    staying: &[&PlacedFootprint],
    circuit: Option<&Circuit>,
    sizes: &BTreeMap<&NetName, usize>,
) -> Vec<Pull> {
    let moving = parts.iter().enumerate().filter(|(_, part)| part.is_chip).map(|(index, part)| Chip {
        part: Some(index),
        pads: part.nets.iter().zip(part.poses[0].spots.iter().cloned()).collect(),
        drawn: drawn(circuit, part.placed.owner),
    });
    let mut staying: Vec<&&PlacedFootprint> = staying.iter().filter(|placed| is_chip(placed)).collect();
    staying.sort_by_key(|placed| (&placed.reference, placed.at));
    let staying = staying.into_iter().map(|placed| Chip {
        part: None,
        pads: pads_by_net(placed),
        drawn: drawn(circuit, placed.owner),
    });
    let chips: Vec<Chip> = moving.chain(staying).collect();

    let mut served: Vec<BTreeMap<&NetName, usize>> = vec![BTreeMap::new(); chips.len()];
    let mut pulls = Vec::new();
    for (index, part) in parts.iter().enumerate().filter(|(_, part)| part.pins == 2) {
        let size = |net: &NetName| sizes.get(net).copied().unwrap_or(0);
        let [a, b] = &part.nets[..] else { continue };
        if size(a).min(size(b)) < SUPPLY {
            continue;
        }
        // The larger one of the two is ground, which has pins all around a chip.
        let (own, supply) = if size(a) <= size(b) { (0, a) } else { (1, b) };
        let places = drawn(circuit, part.placed.owner);
        let able = chips.iter().enumerate().filter(|(_, chip)| chip.pads.contains_key(a) && chip.pads.contains_key(b));
        let load = |chip: usize| {
            let served = served[chip].get(supply).copied().unwrap_or(0);
            served as f64 / chips[chip].pads.get(supply).map_or(1, Vec::len) as f64
        };
        let by_distance = |(one, chip): &(usize, &Chip), (two, other): &(usize, &Chip)| -> Ordering {
            let away = |chip: &Chip| distance(&places, &chip.drawn).unwrap_or(i64::MAX);
            away(chip).cmp(&away(other)).then(load(*one).total_cmp(&load(*two)))
        };
        let Some((chosen, chip)) = able.min_by(by_distance) else { continue };
        let turn = served[chosen].entry(supply).or_default();
        let pads = &chip.pads[supply];
        // One after the other, so that every supply pin gets its share.
        let pad = *turn % pads.len();
        *turn += 1;
        let mut members = vec![Member { part: index, net: own, only: None }];
        let fixed = match chip.part {
            Some(other) => {
                let net = parts[other].nets.iter().position(|net| net == supply).unwrap_or(0);
                members.push(Member { part: other, net, only: Some(pad) });
                Vec::new()
            }
            None => vec![vec![pads[pad]]],
        };
        pulls.push(Pull::new(WEIGHT, members, fixed));
    }
    pulls
}

fn drawn(circuit: Option<&Circuit>, owner: FootprintOwner) -> Vec<(PageId, Point)> {
    let FootprintOwner::Component(id) = owner else { return Vec::new() };
    let component = circuit.and_then(|circuit| circuit.component(id));
    component.into_iter().flat_map(|component| &component.units).map(|unit| (unit.page, unit.at)).collect()
}

/// Between the nearest units that are drawn on the same page.
fn distance(a: &[(PageId, Point)], b: &[(PageId, Point)]) -> Option<i64> {
    let pairs = a.iter().flat_map(|a| b.iter().filter(move |b| a.0 == b.0).map(move |b| (a.1, b.1)));
    pairs.map(|(a, b)| (a.x - b.x).abs() + (a.y - b.y).abs()).min()
}
