//! What it takes to lay a group out like the chosen components (A799).

use std::{collections::HashSet, sync::Arc};

use allsmith_copper_geometry::{Copper, RegionMap};
use allsmith_electronics_model::{
    Area, AreaId, AreaKind, Board, Motion, NetName, Placement, Region, Track, TrackId, Via, ViaId,
};
use allsmith_electronics_state::{BoardItem, BoardState, Outline, PlacedFootprint};

use super::{
    copper::{Bunch, Laid, Members},
    motion,
    pattern::{Group, Pattern},
};
use crate::{
    Remark,
    part::{item, name},
    settled::Settled,
};

/// A group to lay out, and which of its components shows where: its place among the others.
#[derive(Clone, Copy)]
pub struct Wish<'g, 'a> {
    pub group: &'g Group<'a>,
    pub stays: usize,
}

pub struct Layout<'g, 'a> {
    pub group: &'g Group<'a>,
    /// Those of its components that do not stand as they should, at their new places.
    pub moved: Vec<Arc<PlacedFootprint>>,
    /// What served nothing but this group.
    pub old: Vec<BoardItem>,
    /// What lies on the board already just as it is wanted.
    pub kept: Vec<BoardItem>,
    pub new: Laid,
    /// Copper that leads on to other components. It is laid only where a pad has none.
    pub leading_on: Vec<Bunch<'a>>,
}

/// The chosen components with their copper.
pub struct Original<'c, 'a> {
    pattern: &'c Pattern<'a>,
    state: &'c BoardState,
    /// Without areas, so that nothing hangs together through them.
    copper: Copper,
    own: Laid,
    leading_on: Vec<Bunch<'a>>,
    /// None as long as the board has no edge.
    inside: Option<RegionMap>,
}

impl<'c, 'a> Original<'c, 'a> {
    pub fn new(board: Settled<'c>, pattern: &'c Pattern<'a>) -> Self {
        let state = board.state;
        let copper = board.copper.with_areas(&[]);
        let chosen = pattern.chosen.iter().map(|part| pattern.wiring.parts[*part]);
        let (own, leading_on) = Members::new(chosen, pattern.nets(), i64::MAX).whole(state, &copper);
        let inside = match &state.outline {
            Outline::Closed { edge, cutouts } => Some(Region { outline: edge.clone(), holes: cutouts.clone() }),
            Outline::Missing { .. } => None,
        };
        let inside = inside.map(|region| RegionMap::new(&[region]));
        Self { pattern, state, copper, own, leading_on, inside }
    }

    /// How a group would lie, or why it cannot lie like the chosen components.
    pub fn repeated<'g>(&self, Wish { group, stays }: Wish<'g, 'a>) -> Result<Layout<'g, 'a>, Remark> {
        let parts = &self.pattern.wiring.parts;
        let both = [self.pattern.chosen[stays], group.partners[stays]].map(|part| parts[part]);
        if let Some(placed) = both.into_iter().find(|placed| !placed.is_placed) {
            return Err(self.left_out(group, placed, "has no place yet to go by"));
        }
        let motion = motion(both[0], both[1]);
        let moved = self.moved(group, &motion)?;
        let (new, mut kept) = self.copy(&self.own, group, &motion);
        let mut leading_on = Vec::new();
        for bunch in &self.leading_on {
            let (laid, known) = self.copy(&bunch.laid, group, &motion);
            let pads = bunch.pads.iter().filter_map(|pad| self.like(group, *pad)).collect();
            leading_on.push(Bunch { net: group.nets[bunch.net], pads, laid });
            kept.extend(known);
        }
        Ok(Layout { group, moved, old: self.old(group), kept, new, leading_on })
    }

    fn left_out(&self, group: &Group, placed: &PlacedFootprint, fault: &str) -> Remark {
        let main = self.pattern.like_main(group);
        let (items, who) = if placed.owner == main.owner {
            (vec![item(main.owner)], "it".to_owned())
        } else {
            (vec![item(main.owner), item(placed.owner)], name(placed))
        };
        Remark { items, what: name(main), reason: format!("was left out, because {who} {fault}") }
    }

    fn moved(&self, group: &Group, motion: &Motion) -> Result<Vec<Arc<PlacedFootprint>>, Remark> {
        let parts = &self.pattern.wiring.parts;
        let mut moved = Vec::new();
        for (own, other) in self.pattern.chosen.iter().zip(&group.partners) {
            let (own, other) = (parts[*own], parts[*other]);
            let Some(place) = own.placement().filter(|_| own.is_placed) else { continue };
            let Placement { at, angle, side, reference_text, value_text, .. } = motion.placement(&place);
            let (reference_place, value_place) = (reference_text, value_text);
            let there =
                PlacedFootprint { at, angle, side, is_placed: true, reference_place, value_place, ..other.clone() };
            let fault = if other.is_locked {
                if stands_like(other, &there) {
                    continue;
                }
                Some("is locked and stands elsewhere")
            } else {
                (self.sticks_out(&there) && !self.sticks_out(own)).then_some("would stick out of the board")
            };
            if let Some(fault) = fault {
                return Err(self.left_out(group, other, fault));
            }
            if there != *other {
                moved.push(Arc::new(there));
            }
        }
        Ok(moved)
    }

    fn sticks_out(&self, placed: &PlacedFootprint) -> bool {
        let mut patches = placed.pads().flat_map(|pad| pad.copper.into_iter().chain(pad.hole));
        let Some(inside) = &self.inside else { return false };
        patches.any(|patch| patch.core.iter().any(|point| inside.at(*point).is_none()))
    }

    fn old(&self, group: &Group<'a>) -> Vec<BoardItem> {
        let partners = group.partners.iter().map(|part| self.pattern.wiring.parts[*part]);
        let nets = self.pattern.nets().map(|(net, is_inner)| (group.nets[net], is_inner));
        // Turned by 45°, a group reaches nearly half as far again.
        let old = Members::new(partners, nets, self.pattern.reach() / 2 * 3).own(self.state, &self.copper);
        let original: HashSet<_> = self.own.items().collect();
        old.items().filter(|item| !original.contains(item)).collect()
    }

    /// The pad of a group that stands for one of the chosen components.
    fn like(&self, group: &Group, pad: BoardItem) -> Option<BoardItem> {
        let BoardItem::Pad { owner, index } = pad else { return None };
        let parts = &self.pattern.wiring.parts;
        let place = self.pattern.chosen.iter().position(|part| parts[*part].owner == owner)?;
        Some(BoardItem::Pad { owner: parts[group.partners[place]].owner, index })
    }

    /// The same copper for a group, as far as it is not on the board yet, and what is there already.
    fn copy(&self, laid: &Laid, group: &Group<'a>, motion: &Motion) -> (Laid, Vec<BoardItem>) {
        let Board { copper_layers, tracks, vias, areas, .. } = &*self.state.board;
        let here = |net: &Option<NetName>| net.as_ref().map(|net| group.nets[net].clone());
        let (mut copied, mut kept) = (Laid::default(), Vec::new());
        for track in &laid.tracks {
            let new = Track { id: TrackId::new(), net: here(&track.net), ..motion.track(track, *copper_layers) };
            let is_same = |known: &&Arc<Track>| {
                let known = Track { id: new.id, ..(***known).clone() };
                known == new || Track { from: known.to, to: known.from, ..known } == new
            };
            match tracks.iter().find(is_same) {
                Some(known) => kept.push(BoardItem::Track(known.id)),
                None => copied.tracks.push(Arc::new(new)),
            }
        }
        for via in &laid.vias {
            let new = Via { id: ViaId::new(), net: here(&via.net), ..motion.via(via, *copper_layers) };
            match vias.iter().find(|known| Via { id: new.id, ..(***known).clone() } == new) {
                Some(known) => kept.push(BoardItem::Via(known.id)),
                None => copied.vias.push(Arc::new(new)),
            }
        }
        for area in &laid.areas {
            let mut new = Area { id: AreaId::new(), ..motion.area(area, *copper_layers) };
            if let AreaKind::Copper { net, .. } = &mut new.kind {
                *net = here(net);
            }
            match areas.iter().find(|known| Area { id: new.id, ..(***known).clone() } == new) {
                Some(known) => kept.push(BoardItem::Area(known.id)),
                None => copied.areas.push(Arc::new(new)),
            }
        }
        (copied, kept)
    }
}

pub fn stands_like(one: &PlacedFootprint, other: &PlacedFootprint) -> bool {
    let place = |placed: &PlacedFootprint| (placed.is_placed, placed.at, placed.angle, placed.side);
    place(one) == place(other)
}
