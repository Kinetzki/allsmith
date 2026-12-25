use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

use allsmith_copper_geometry::{Copper, Group};
use allsmith_electronics_model::{
    AreaId, Board, CopperIds, LooseFootprint, LooseId, LoosePad, MarkId, NetName, TrackId, ViaId,
};
use allsmith_electronics_state::{BoardItem, BoardState, FilledArea, FootprintOwner, Netlist, PlacedFootprint};

use crate::heirs::{Pin, heirs};

/// The copper that lies on a board while its circuit changes. All of it, also the pads, still has the nets from before.
pub struct LaidCopper<'a> {
    copper: Copper,
    /// Those of the copper, in the same order.
    areas: Vec<Arc<FilledArea>>,
    footprints: HashMap<FootprintOwner, &'a PlacedFootprint>,
    loose: HashMap<LooseId, &'a LooseFootprint>,
}

/// Copper that has a net of its own.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Owned {
    Track(TrackId),
    Via(ViaId),
    Area(AreaId),
    Drawing(MarkId),
    Pad(LoosePad),
}

impl<'a> LaidCopper<'a> {
    /// What `board` no longer has, or has given another net, is left out.
    pub fn new(board: &'a Board, earlier: &'a BoardState) -> Self {
        let nets: HashMap<_, _> = board.areas.iter().map(|area| (area.id, area.kind.net())).collect();
        let is_there = |filled: &&Arc<FilledArea>| nets.get(&filled.area) == Some(&filled.net.as_ref());
        let areas: Vec<_> = earlier.areas.iter().filter(is_there).cloned().collect();
        Self {
            copper: Copper::new(board, &earlier.footprints).with_areas(&areas),
            areas,
            footprints: earlier.footprints.iter().map(|placed| (placed.owner, &**placed)).collect(),
            loose: board.loose.iter().map(|loose| (loose.id, &**loose)).collect(),
        }
    }

    /// The copper of a net that goes to other nets than `main`. Each group goes to the net of most of its pads, and one
    /// without the pad of a component stays with `main`.
    pub fn shares<'n>(&self, net: &NetName, main: &'n NetName, after: &'n Netlist) -> BTreeMap<&'n NetName, CopperIds> {
        let groups = self.copper.groups(net);
        let pins: Vec<Vec<Pin>> = groups.iter().map(|group| self.pins(group)).collect();
        let heir_of = |groups: &[usize]| {
            let pins = groups.iter().flat_map(|group| pins[*group].iter().copied());
            heirs(pins, main, after).first().copied().unwrap_or(main)
        };
        let heirs_of_groups: Vec<_> = (0..groups.len()).map(|group| heir_of(&[group])).collect();

        let mut places: BTreeMap<Owned, Vec<usize>> = BTreeMap::new();
        for (index, group) in groups.iter().enumerate() {
            for owned in self.owned(net, group) {
                let places = places.entry(owned).or_default();
                if places.last() != Some(&index) {
                    places.push(index);
                }
            }
        }
        let mut shares: BTreeMap<&NetName, CopperIds> = BTreeMap::new();
        for (owned, groups) in places {
            // An area can have pieces in several groups, and a loose footprint several pads with one number.
            let heir = if let [group] = groups[..] { heirs_of_groups[group] } else { heir_of(&groups) };
            if heir != main {
                owned.add_to(shares.entry(heir).or_default());
            }
        }
        shares
    }

    fn items(&self, group: &Group) -> impl Iterator<Item = BoardItem> {
        group.shapes.iter().map(|shape| self.copper.shapes()[*shape].item)
    }

    /// One for each pad of a component.
    fn pins(&self, group: &Group) -> Vec<Pin<'a>> {
        let mut pads: Vec<_> = self.items(group).filter(|item| matches!(item, BoardItem::Pad { .. })).collect();
        // Without a hole, a pad has a shape of its own on each layer.
        pads.dedup();
        let pins = pads.into_iter().filter_map(|pad| match pad {
            BoardItem::Pad { owner: owner @ FootprintOwner::Component(component), index } => {
                Some((component, self.number(owner, index)?))
            }
            _ => None,
        });
        pins.collect()
    }

    fn owned(&self, net: &NetName, group: &Group) -> impl Iterator<Item = Owned> {
        let of_shapes = self.items(group).filter_map(move |item| match item {
            BoardItem::Track(id) => Some(Owned::Track(id)),
            BoardItem::Via(id) => Some(Owned::Via(id)),
            BoardItem::Drawing(id) => Some(Owned::Drawing(id)),
            BoardItem::Pad { owner: owner @ FootprintOwner::Loose(footprint), index } => {
                let number = self.number(owner, index)?;
                let is_there = self.loose.get(&footprint)?.pads.get(number) == Some(net);
                is_there.then(|| Owned::Pad(LoosePad { footprint, number: number.to_owned() }))
            }
            _ => None,
        });
        of_shapes.chain(group.pieces.iter().map(move |piece| Owned::Area(self.areas[piece.area].area)))
    }

    fn number(&self, owner: FootprintOwner, pad: usize) -> Option<&'a str> {
        Some(&self.footprints.get(&owner)?.footprint.pads.get(pad)?.number)
    }
}

impl Owned {
    fn add_to(self, copper: &mut CopperIds) {
        match self {
            Self::Track(id) => copper.tracks.push(id),
            Self::Via(id) => copper.vias.push(id),
            Self::Area(id) => copper.areas.push(id),
            Self::Drawing(id) => copper.drawings.push(id),
            Self::Pad(pad) => copper.pads.push(pad),
        }
    }
}
