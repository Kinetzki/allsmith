use std::{cell::OnceCell, collections::HashMap};

use allsmith_copper_geometry::{Copper, CopperShape, Hole, RegionMap, distance};
use allsmith_electronics_model::{Minimums, NetClass, NetName, Pad, PadKind, Rules};
use allsmith_electronics_state::{BoardItem, BoardState, FootprintOwner, PlacedFootprint};

use crate::courtyard::{Courtyard, Malformed, courtyards};

/// A rule is only broken when more than this is missing, in nanometres (A126).
pub const TOLERANCE: i64 = 1_000;
/// Whatever misses by less counts as touching for the crate that measures distances.
pub const SNAP: i64 = 3;

/// A board with everything that several checks ask for.
pub struct Ground<'a> {
    pub state: &'a BoardState,
    pub copper: &'a Copper,
    // Only made when somebody asks, because all of them take longer than the check of a new track.
    footprints: OnceCell<HashMap<FootprintOwner, &'a PlacedFootprint>>,
    fills: OnceCell<Vec<RegionMap>>,
    courtyards: OnceCell<Vec<Result<Courtyard, Malformed>>>,
}

impl<'a> Ground<'a> {
    pub fn new(state: &'a BoardState, copper: &'a Copper) -> Self {
        let (footprints, fills, courtyards) = Default::default();
        Self { state, copper, footprints, fills, courtyards }
    }

    pub fn minimum(&self) -> &'a Minimums {
        &self.state.board.rules.minimum
    }

    pub fn footprint(&self, owner: FootprintOwner) -> Option<&'a PlacedFootprint> {
        let all = || self.state.footprints.iter().map(|footprint| (footprint.owner, &**footprint)).collect();
        self.footprints.get_or_init(all).get(&owner).copied()
    }

    pub fn pad(&self, item: BoardItem) -> Option<&'a Pad> {
        match item {
            BoardItem::Pad { owner, index } => self.footprint(owner)?.footprint.pads.get(index),
            _ => None,
        }
    }

    /// Whether it is a contact of a plug-in card. These belong at the edge of the board.
    pub fn is_contact(&self, item: BoardItem) -> bool {
        self.pad(item).is_some_and(|pad| pad.kind == PadKind::Contact)
    }

    /// Components without a place lie beside it, and nothing about them is checked (A129).
    pub fn is_on_board(&self, item: BoardItem) -> bool {
        item.owner().is_none_or(|owner| self.footprint(owner).is_some_and(|footprint| footprint.is_placed))
    }

    pub fn shapes(&self) -> impl Iterator<Item = &'a CopperShape> {
        self.copper.shapes().iter().filter(|shape| self.is_on_board(shape.item))
    }

    pub fn holes(&self) -> impl Iterator<Item = &'a Hole> {
        self.copper.holes().iter().filter(|hole| self.is_on_board(hole.item))
    }

    /// The pieces of each filled area, in the order of `BoardState::areas`.
    pub fn fills(&self) -> &[RegionMap] {
        self.fills.get_or_init(|| self.state.areas.iter().map(|area| RegionMap::new(&area.pieces)).collect())
    }

    pub fn courtyards(&self) -> &[Result<Courtyard, Malformed>] {
        self.courtyards.get_or_init(|| courtyards(&self.state.footprints))
    }
}

/// Tells the class of a net, for whoever asks for many of them.
pub fn classes_of<'r>(rules: &'r Rules) -> impl Fn(&NetName) -> &'r NetClass {
    let named = rules.classes.iter().flat_map(|named| named.nets.iter().map(|net| (net, &named.class)));
    let named: HashMap<&NetName, &NetClass> = named.collect();
    move |net| named.get(net).copied().unwrap_or(&rules.default)
}

/// Whether the item can belong to a net. KiCad treats the graphics of footprints and all texts differently.
pub fn can_have_net(item: BoardItem) -> bool {
    !matches!(item, BoardItem::Footprint(_) | BoardItem::Caption { .. } | BoardItem::Text(_))
}

pub fn touch(a: &CopperShape, b: &CopperShape) -> bool {
    a.patches.iter().any(|patch| b.patches.iter().any(|other| distance(patch, other) == 0.0))
}

pub fn is_pad(item: BoardItem) -> bool {
    matches!(item, BoardItem::Pad { .. })
}

/// Sorts items so that the one which is easier to move comes first.
pub fn order(item: BoardItem) -> (u8, BoardItem) {
    let rank = match item {
        BoardItem::Track(_) => 0,
        BoardItem::Via(_) => 1,
        BoardItem::Drawing(_) => 2,
        BoardItem::Text(_) | BoardItem::Caption { .. } => 3,
        BoardItem::Footprint(_) => 4,
        BoardItem::Pad { .. } => 5,
        BoardItem::Area(_) => 6,
    };
    (rank, item)
}
