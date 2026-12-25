//! Some footprints join nets on purpose, such as a bridge between two grounds (A176).

use std::collections::BTreeSet;

use allsmith_electronics_model::NetName;
use allsmith_electronics_state::{BoardItem, PlacedFootprint};

use crate::{CopperShape, distance};

pub struct NetTies {
    /// The nets of each group with the positions of its pads in the footprint.
    groups: Vec<(BTreeSet<usize>, Vec<NetName>)>,
}

impl NetTies {
    pub fn of(footprint: &PlacedFootprint) -> Self {
        let groups = footprint.footprint.net_ties.iter().map(|numbers| {
            let pads = footprint.footprint.pads.iter().enumerate();
            let pads: BTreeSet<_> =
                pads.filter(|(_, pad)| numbers.contains(&pad.number)).map(|(index, _)| index).collect();
            let nets: BTreeSet<_> = pads.iter().filter_map(|index| footprint.nets.get(*index)?.clone()).collect();
            (pads, nets.into_iter().collect())
        });
        Self { groups: groups.collect() }
    }

    pub fn mark_pads<'a>(&self, pads: impl Iterator<Item = &'a mut CopperShape>) {
        if self.groups.is_empty() {
            return;
        }
        for shape in pads {
            if let BoardItem::Pad { index, .. } = shape.item
                && let Some((_, nets)) = self.groups.iter().find(|(pads, _)| pads.contains(&index))
            {
                shape.tied.clone_from(nets);
            }
        }
    }

    /// Something that a footprint draws belongs to the nets of the pads it touches.
    pub fn marked<T>(&self, drawn: CopperShape, pads: &[(CopperShape, T)]) -> CopperShape {
        if self.groups.is_empty() {
            return drawn;
        }
        let touches = |pad: &CopperShape| {
            pad.layers.iter().any(|layer| drawn.layers.contains(layer))
                && pad.patches.iter().any(|patch| drawn.patches.iter().any(|other| distance(patch, other) == 0.0))
        };
        let tied: BTreeSet<_> = pads.iter().filter(|(pad, _)| touches(pad)).flat_map(|(pad, _)| &pad.tied).collect();
        CopperShape { tied: tied.into_iter().cloned().collect(), ..drawn }
    }
}
