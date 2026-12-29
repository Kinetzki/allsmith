//! What is seen of a finished board from outside.

use std::collections::HashSet;

use allsmith_electronics_model::{Layer, LayerSet, Patch, Point, Region, Side};
use allsmith_electronics_state::{BoardItem, BoardState, FootprintOwner};

use super::lay_out;
use crate::{BoardView, parallel, surface::outlines};

/// What lies on an outer side of a board, as closed outlines in whole nanometres.
///
/// They run counterclockwise around what they cover, and clockwise around a hole in it. None crosses itself, but they
/// can lie over each other.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OuterSide {
    pub copper: Vec<Vec<Point>>,
    /// In the solder mask.
    pub openings: Vec<Vec<Point>>,
    pub printing: Vec<Vec<Point>>,
    /// Of the vias that reach this side.
    pub via_holes: Vec<Vec<Point>>,
}

pub fn of(state: &BoardState) -> [OuterSide; 2] {
    let sides = [Side::Front, Side::Back];
    let layers = |side: Side| [Layer::Copper(side.copper()), Layer::Mask(side), Layer::Print(side)];
    let shown: LayerSet = sides.into_iter().flat_map(layers).collect();
    let waiting = state.footprints.iter().filter(|footprint| !footprint.is_placed);
    let waiting: HashSet<FootprintOwner> = waiting.map(|footprint| footprint.owner).collect();
    let has = |layer: Layer, item: BoardItem| match item {
        // Without a ring only something for a click is drawn there.
        BoardItem::Via(via) => !state.bare_vias.get(&via).is_some_and(|layers| layers.contains(layer)),
        _ => item.owner().is_none_or(|owner| !waiting.contains(&owner)),
    };
    let mut made = lay_out(state, &BoardView { layers: shown, top: None, open_connections: false }).made(has);
    let of_vias = |side: Side| {
        let reaching = state.board.vias.iter().filter(move |via| via.reaches(side.copper()));
        reaching.map(|via| Patch::disc(via.at, via.hole.nm() / 2)).collect()
    };
    let parts = sides.into_iter().flat_map(|side| {
        let on_layers = layers(side).map(|layer| made.remove(&layer).unwrap_or_default());
        on_layers.into_iter().chain([of_vias(side)])
    });
    let mut parts =
        parallel::map(parts.collect(), |patches: Vec<Patch>| patches.iter().flat_map(outlines).collect::<Vec<_>>())
            .into_iter();
    let mut next = || parts.next().unwrap_or_default();
    sides.map(|side| {
        let (mut copper, openings, printing, via_holes) = (next(), next(), next(), next());
        let areas = state.areas.iter().filter(|area| area.layer == side.copper());
        copper.extend(areas.flat_map(|area| &area.pieces).flat_map(Region::rings).map(<[Point]>::to_vec));
        OuterSide { copper, openings, printing, via_holes }
    })
}
