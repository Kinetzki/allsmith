//! Draws the holes of pads and vias.

use std::{collections::BTreeMap, fmt::Display, slice, sync::Arc};

use allsmith_electronics_model::{CopperLayer, Layer, PadKind, Patch, Point, Shape, Via};
use allsmith_electronics_state::PlacedPad;
use allsmith_flat_scene::{Pen, Piece};

use crate::{
    colors,
    surface::{cover, hand_to},
};

/// How thick KiCad draws the metal on the wall of a hole.
const WALL: i64 = 30_000;

/// Each belongs to its pad or via, so that it moves and lights up together with it.
pub struct Holes {
    unplated: Pen,
    pad_walls: Pen,
    pads: Pen,
    via_walls: Pen,
    vias: Pen,
    /// Of vias that end inside the board: the half of the hole that has the colour of this layer.
    blind_vias: BTreeMap<CopperLayer, Pen>,
}

impl Default for Holes {
    fn default() -> Self {
        Self {
            unplated: Pen::new("holes/unplated", colors::UNPLATED_HOLE),
            pad_walls: Pen::new("holes/pad walls", colors::PAD_HOLE_WALL),
            pads: Pen::new("holes/pads", colors::PAD_HOLE),
            via_walls: Pen::new("holes/via walls", colors::VIA_HOLE_WALL),
            vias: Pen::new("holes/vias", colors::VIA_HOLE),
            blind_vias: BTreeMap::new(),
        }
    }
}

impl Holes {
    pub fn drill_pad(&mut self, pad: &PlacedPad, item: Option<impl Display>) {
        let Some(hole) = &pad.hole else {
            return;
        };
        if pad.pad.kind == PadKind::Hole {
            cover(hand_to(&mut self.unplated, item.as_ref()), slice::from_ref(hole));
            return;
        }
        let wall = WALL.min(pad.pad.shape.size().smaller().nm() / 2);
        cover(hand_to(&mut self.pad_walls, item.as_ref()), &[hole.clone().grown(wall)]);
        cover(hand_to(&mut self.pads, item.as_ref()), slice::from_ref(hole));
    }

    pub fn drill_via(&mut self, via: &Via, item: Option<impl Display>) {
        let radius = via.hole.nm() / 2;
        let wall = (radius + WALL).min(via.diameter.nm() / 2);
        cover(hand_to(&mut self.via_walls, item.as_ref()), &[Patch::disc(via.at, wall)]);
        let (upper, lower) = (via.from.min(via.to), via.from.max(via.to));
        if (upper, lower) == (CopperLayer::FRONT, CopperLayer::BACK) {
            cover(hand_to(&mut self.vias, item.as_ref()), &[Patch::disc(via.at, radius)]);
            return;
        }
        for (layer, top) in [(upper, radius), (lower, -radius)] {
            let half = Shape::Arc {
                start: via.at - Point::nm(radius, 0),
                middle: via.at + Point::nm(0, top),
                end: via.at + Point::nm(radius, 0),
            };
            let new = || Pen::new(format!("holes/blind vias {layer}"), colors::layer(Layer::Copper(layer)));
            let pen = self.blind_vias.entry(layer).or_insert_with(new);
            cover(hand_to(pen, item.as_ref()), &[Patch::polygon(half.path())]);
        }
    }

    /// From the bottom to the top.
    pub fn finish(self) -> Vec<Arc<Piece>> {
        let pens = [self.unplated, self.pad_walls, self.pads, self.via_walls, self.vias];
        pens.into_iter().chain(self.blind_vias.into_values()).filter_map(Pen::finish).collect()
    }
}
