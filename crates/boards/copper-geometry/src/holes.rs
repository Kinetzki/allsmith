//! Finds the holes of a board. Copper keeps away from them, whatever layer it lies on.

use std::sync::Arc;

use allsmith_electronics_model::{Board, CopperLayer, Layer, LayerSet, NetName, PadKind, Patch};
use allsmith_electronics_state::{BoardItem, PlacedFootprint};

use crate::{Clearance, clearance::ClassClearances, collect::pad_clearance};

#[derive(Debug, Clone, PartialEq)]
pub struct Hole {
    /// A pad or a via.
    pub item: BoardItem,
    pub net: Option<NetName>,
    pub patch: Patch,
    /// Whether its wall is copper of its net.
    pub is_plated: bool,
    /// The copper layers it goes through.
    pub layers: LayerSet,
    pub clearance: Clearance,
}

impl Hole {
    /// Such holes are milled and not drilled.
    pub fn is_slot(&self) -> bool {
        self.patch.core.len() > 1
    }
}

pub fn holes_on(board: &Board, footprints: &[Arc<PlacedFootprint>], classes: &ClassClearances) -> Vec<Hole> {
    let all: LayerSet = CopperLayer::stack(board.copper_layers).map(Layer::Copper).collect();
    let of_pads = footprints.iter().flat_map(|footprint| footprint.pads()).filter_map(|placed| {
        let clearance = pad_clearance(&placed, classes);
        let is_plated = placed.pad.kind == PadKind::Through;
        let net = placed.net.cloned();
        Some(Hole { item: placed.item, net, patch: placed.hole?, is_plated, layers: all, clearance })
    });
    let of_vias = board.vias.iter().map(|via| Hole {
        item: BoardItem::Via(via.id),
        net: via.net.clone(),
        patch: Patch::disc(via.at, via.hole.nm() / 2),
        is_plated: true,
        layers: CopperLayer::stack(board.copper_layers)
            .filter(|layer| via.reaches(*layer))
            .map(Layer::Copper)
            .collect(),
        clearance: classes.of(via.net.as_ref()),
    });
    of_pads.chain(of_vias).collect()
}
