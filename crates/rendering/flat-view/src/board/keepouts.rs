//! Draws keep-out areas as KiCad does, with an outline and wide hatching. What lies there still shows.

use std::sync::Arc;

use allsmith_electronics_model::{AreaKind, Layer, LayerSet, Point};
use allsmith_electronics_state::{BoardItem, BoardState, PlacedFootprint};

use super::{
    HAIRLINE, along, hatching,
    layers::{Kind, Layers},
};

/// Between two lines of the hatching, along an axis.
const SPACING: i64 = 1_000_000;
/// Boards that make sense stay far below. With more, the lines stand wider apart.
const MOST_CROSSINGS: i64 = 100_000;

struct Keepout {
    item: BoardItem,
    /// Only those that are shown.
    layers: Vec<Layer>,
    /// The outline and what is cut out of it.
    rings: Vec<Vec<Point>>,
}

/// Those of the board and of its footprints.
pub fn put(layers: &mut Layers, state: &BoardState) {
    let shown = |wanted: LayerSet| wanted.iter().filter(|layer| layers.shows(*layer)).collect();
    let mut keepouts = Vec::new();
    for area in state.board.areas.iter().filter(|area| matches!(area.kind, AreaKind::Keepout { .. })) {
        let rings = [&area.outline].into_iter().chain(&area.cutouts).cloned().collect();
        keepouts.push(Keepout { item: BoardItem::Area(area.id), layers: shown(area.layers), rings });
    }
    for placed in state.footprints.iter().map(Arc::as_ref) {
        let PlacedFootprint { owner, footprint, .. } = placed;
        let frame = placed.frame();
        for keepout in &footprint.keepouts {
            let outline = keepout.outline.iter().map(|corner| frame.point(*corner)).collect();
            let layers = shown(placed.layers(keepout.layers));
            keepouts.push(Keepout { item: BoardItem::Footprint(*owner), layers, rings: vec![outline] });
        }
    }
    let spacing = SPACING * (1 + keepouts.iter().map(Keepout::crossings).sum::<i64>() / MOST_CROSSINGS);
    for Keepout { item, layers: shown, rings } in keepouts {
        let mut lines = along(&rings, HAIRLINE);
        lines.extend(hatching::lines(&rings, spacing));
        for layer in shown {
            layers.put(layer, Kind::Keepouts, Some(item), lines.clone());
        }
    }
}

impl Keepout {
    /// On all layers together.
    fn crossings(&self) -> i64 {
        let on_one: i64 = self.rings.iter().map(|ring| hatching::crossings(ring, SPACING)).sum();
        on_one * self.layers.len() as i64
    }
}
