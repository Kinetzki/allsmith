//! The board that a file is written from.

use std::collections::BTreeMap;

use allsmith_copper_geometry::{Copper, CopperShape, Hole, distance};
use allsmith_electronics_model::{Bounds, CopperLayer, Frame, Layer, LayerSet, Patch, Point};
use allsmith_electronics_state::{BoardItem, BoardState, FootprintOwner, Outline, PlacedFootprint};

use crate::{WriteError, grid::origin, labels::Label, surfaces::place_in};

pub struct Ground<'a> {
    pub state: &'a BoardState,
    pub copper: &'a Copper,
    pub layers: Vec<CopperLayer>,
    pub edge: &'a [Point],
    pub cutouts: &'a [Vec<Point>],
    /// Of the board.
    pub bounds: Bounds,
    /// Where all places in the file are seen from.
    pub origin: Point,
    /// Those that have a place.
    pub footprints: BTreeMap<FootprintOwner, &'a PlacedFootprint>,
    plated: BTreeMap<BoardItem, &'a Hole>,
}

impl<'a> Ground<'a> {
    pub fn new(state: &'a BoardState, copper: &'a Copper) -> Result<Self, WriteError> {
        let (edge, cutouts) = match &state.outline {
            Outline::Closed { edge, cutouts } => (edge, cutouts),
            Outline::Missing { reason } => return Err(WriteError::NoOutline { reason: reason.clone() }),
        };
        let Some(bounds) = Bounds::of(edge.iter().copied()) else {
            return Err(WriteError::NoOutline { reason: "it has no corners".into() });
        };
        let footprints = state.footprints.iter().filter(|footprint| footprint.is_placed);
        let plated = copper.holes().iter().filter(|hole| hole.is_plated);
        Ok(Self {
            state,
            copper,
            layers: CopperLayer::stack(state.board.copper_layers).collect(),
            edge,
            cutouts,
            bounds,
            origin: origin(bounds),
            footprints: footprints.map(|footprint| (footprint.owner, &**footprint)).collect(),
            plated: plated.map(|hole| (hole.item, hole)).collect(),
        })
    }

    /// A component without a place only lies beside the board until it gets one.
    pub fn is_placed(&self, item: BoardItem) -> bool {
        match item {
            BoardItem::Footprint(owner) | BoardItem::Pad { owner, .. } => self.footprints.contains_key(&owner),
            _ => true,
        }
    }

    /// Whether the router has to know of something with these bounds. What lies wholly beside the board is in nobody's
    /// way, and the router would try in vain to lead a track there.
    pub fn has(&self, item: BoardItem, bounds: Bounds) -> bool {
        self.is_placed(item) && bounds.overlaps(&self.bounds)
    }

    pub fn is_on(&self, layers: LayerSet, index: usize) -> bool {
        self.layers.get(index).is_some_and(|layer| layers.contains(Layer::Copper(*layer)))
    }

    /// The names of those that the board has.
    pub fn names(&self, layers: LayerSet) -> Vec<String> {
        let on: Vec<_> = (0..self.layers.len()).filter(|index| self.is_on(layers, *index)).collect();
        if on.len() == self.layers.len() {
            return vec![ALL_LAYERS.to_owned()];
        }
        on.into_iter().map(|index| Label::Layer(index).to_string()).collect()
    }

    /// Of a pad or a via.
    pub fn plated_hole(&self, item: BoardItem) -> Option<&'a Hole> {
        self.plated.get(&item).copied()
    }

    /// Where tracks to this copper end. In a pad that is the middle, unless there is no copper.
    pub fn middle(&self, shape: &CopperShape) -> Option<Point> {
        let is_copper = |at: &Point| shape.patches.iter().any(|patch| distance(&Patch::disc(*at, 0), patch) == 0.0);
        self.middle_of_pad(shape.item).filter(is_copper).or_else(|| shape.patches.iter().find_map(place_in))
    }

    /// Of its hole, or else of its copper.
    fn middle_of_pad(&self, item: BoardItem) -> Option<Point> {
        let BoardItem::Pad { owner, index } = item else { return None };
        let footprint = self.footprints.get(&owner)?;
        let pad = footprint.footprint.pads.get(index)?;
        let from_hole = if pad.hole.is_some() { Point::ORIGIN } else { pad.offset };
        Some(footprint.frame().then(&Frame::new(pad.at, pad.angle)).point(from_hole))
    }
}

/// Specctra's name for all layers that carry tracks.
pub const ALL_LAYERS: &str = "signal";
