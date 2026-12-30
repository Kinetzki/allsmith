//! Pieces that lie wholly on another piece of the same net.

use std::collections::{BTreeSet, HashSet};

use allsmith_copper_geometry::{Copper, CopperShape, distance};
use allsmith_electronics_model::{Bounds, Layer, NetName, Patch};
use allsmith_electronics_state::BoardItem;

use super::is_of;
use crate::geometry::{SNAP, is_disc_on, is_on};

/// Of two that are the same, the later one.
pub fn find(copper: &Copper, nets: &BTreeSet<NetName>) -> HashSet<BoardItem> {
    let mut doubled = HashSet::new();
    for shape in copper.shapes().iter().rev().filter(|shape| is_of(nets, shape)) {
        let is_doubled = match shape.item {
            BoardItem::Track(_) => lies_on_track(copper, shape, &doubled),
            BoardItem::Via(_) => stands_in_hole(copper, shape, &doubled),
            _ => false,
        };
        if is_doubled {
            doubled.insert(shape.item);
        }
    }
    doubled
}

fn lies_on_track(copper: &Copper, track: &CopperShape, gone: &HashSet<BoardItem>) -> bool {
    let Some(layer) = track.layers.iter().find_map(Layer::copper) else { return false };
    let mut others = copper.near(layer, track.bounds).filter(|other| {
        let is_track = matches!(other.item, BoardItem::Track(_)) && other.item != track.item;
        is_track && other.net == track.net && !gone.contains(&other.item)
    });
    others.any(|other| is_within(&track.patches[0], &other.patches[0]))
}

/// Whether one line with round ends lies within another.
fn is_within(line: &Patch, other: &Patch) -> bool {
    let middle = Patch { core: other.core.clone(), radius: 0 };
    let room = (other.radius - line.radius) as f64;
    room >= 0.0 && line.core.iter().all(|end| distance(&middle, &Patch::disc(*end, 0)) <= room + SNAP)
}

/// Whether another via or a pad has its hole in the same place, and copper wherever this via has some.
fn stands_in_hole(copper: &Copper, via: &CopperShape, gone: &HashSet<BoardItem>) -> bool {
    let (at, radius) = (via.bounds.center(), via.patches[0].radius);
    let spot = Bounds { min: at, max: at };
    let Some(own) = copper.holes_near(spot).find(|hole| hole.item == via.item) else { return false };
    let mut others = copper.holes_near(spot).filter(|hole| {
        let is_other = hole.item != via.item && !gone.contains(&hole.item);
        is_other && hole.is_plated && hole.net == via.net && is_on(std::slice::from_ref(&hole.patch), at)
    });
    others.any(|hole| {
        let covers = |layer| {
            let mut shapes = copper.near(layer, spot).filter(|shape| shape.item == hole.item);
            shapes.any(|shape| is_disc_on(&shape.patches, at, radius))
        };
        own.layers.without(hole.layers).is_empty() && via.layers.iter().filter_map(Layer::copper).all(covers)
    })
}
