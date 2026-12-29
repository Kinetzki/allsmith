//! Compares all copper with everything around it.

use std::collections::{HashMap, hash_map::Entry};

use allsmith_copper_geometry::{CopperShape, Hole};
use allsmith_electronics_model::Layer;
use allsmith_electronics_state::{BoardItem, BoardRule};

use crate::{
    clash::{Clash, shared_layer},
    findings::{Findings, MOST_COUNTED},
    ground::{Ground, order},
};

const RULES: [BoardRule; 5] = [
    BoardRule::Clearance,
    BoardRule::ShortingItems,
    BoardRule::TracksCrossing,
    BoardRule::HoleClearance,
    BoardRule::CopperEdgeClearance,
];

/// Two items that come too near in several places are one mistake, shown where it is worst.
pub fn check(ground: &Ground, findings: &mut Findings) {
    let reach = ground.copper.reach();
    let mut clashes: Vec<Clash> = Vec::new();
    let mut known: HashMap<[BoardItem; 2], usize> = HashMap::new();
    for clash in
        ground.shapes().flat_map(|shape| around(ground, shape, reach, |other| order(shape.item) < order(other)))
    {
        let [a, b] = clash.items();
        match known.entry(if a < b { [a, b] } else { [b, a] }) {
            Entry::Occupied(place) => {
                let known = &mut clashes[*place.get()];
                if clash.is_worse_than(known) {
                    *known = clash;
                }
            }
            Entry::Vacant(place) => {
                place.insert(clashes.len());
                clashes.push(clash);
            }
        }
        if clashes.len() == MOST_COUNTED {
            RULES.iter().for_each(|rule| findings.cut_short(*rule));
            break;
        }
    }
    for clash in &clashes {
        findings.add(clash.rule, || clash.finding(ground));
    }
}

/// Everything that this copper comes too near to. Of all other copper, only what is wanted is looked at.
pub fn around<'s>(
    ground: &'s Ground,
    shape: &'s CopperShape,
    reach: i64,
    is_wanted: impl Fn(BoardItem) -> bool + Copy + 's,
) -> impl Iterator<Item = Clash<'s>> {
    let others = copper_around(ground, shape, reach).filter(move |other| is_wanted(other.item));
    let with_copper = others.filter_map(|other| Clash::of_copper(ground, shape, other));
    let with_holes =
        ground.copper.holes_near(shape.bounds.grown(reach)).filter_map(|hole| Clash::of_hole(ground, shape, hole));
    with_copper.chain(with_holes)
}

/// What shares several layers with it only comes once, because it lies alike on all of them.
pub fn copper_around<'s>(
    ground: &'s Ground,
    shape: &'s CopperShape,
    reach: i64,
) -> impl Iterator<Item = &'s CopperShape> {
    let bounds = shape.bounds.grown(reach);
    shape.layers.iter().filter_map(Layer::copper).flat_map(move |layer| {
        let near = ground.copper.near(layer, bounds);
        near.filter(move |other| shared_layer(shape.layers, other.layers) == Some(layer))
    })
}

/// All copper that comes too near to this hole.
pub fn around_hole<'s>(ground: &'s Ground, hole: &'s Hole, reach: i64) -> impl Iterator<Item = Clash<'s>> {
    let bounds = hole.patch.bounds().map(|bounds| bounds.grown(reach));
    hole.layers.iter().filter_map(Layer::copper).flat_map(move |layer| {
        let near = bounds.into_iter().flat_map(move |bounds| ground.copper.near(layer, bounds));
        let near = near.filter(move |shape| shared_layer(shape.layers, hole.layers) == Some(layer));
        near.filter_map(|shape| Clash::of_hole(ground, shape, hole))
    })
}
