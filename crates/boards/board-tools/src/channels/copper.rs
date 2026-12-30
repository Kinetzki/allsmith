//! What copper belongs to a group of components (A799).

use std::{
    collections::{BTreeMap, HashSet},
    sync::Arc,
};

use allsmith_copper_geometry::Copper;
use allsmith_electronics_model::{Area, Bounds, NetName, Point, Track, Via};
use allsmith_electronics_state::{BoardItem, BoardState, FootprintOwner, PlacedFootprint};

use crate::part::Part;

/// What lies no further than this beside a group still lies among its components, in nanometres.
pub const BESIDE: i64 = 1_000_000;

#[derive(Debug, Default)]
pub struct Laid {
    pub tracks: Vec<Arc<Track>>,
    pub vias: Vec<Arc<Via>>,
    pub areas: Vec<Arc<Area>>,
}

/// Copper on pads of a group that leads on to other components, as far as it lies among those of the group.
pub struct Bunch<'a> {
    pub net: &'a NetName,
    pub pads: Vec<BoardItem>,
    pub laid: Laid,
}

impl Laid {
    pub fn items(&self) -> impl Iterator<Item = BoardItem> {
        let areas = self.areas.iter().map(|area| BoardItem::Area(area.id));
        items(&self.tracks, &self.vias).chain(areas)
    }

    pub fn append(&mut self, other: &Self) {
        self.tracks.extend_from_slice(&other.tracks);
        self.vias.extend_from_slice(&other.vias);
        self.areas.extend_from_slice(&other.areas);
    }
}

impl Bunch<'_> {
    /// Whether one of the pads has no track or via yet.
    pub fn is_needed(&self, copper: &Copper) -> bool {
        let groups: Vec<_> = joined(copper, self.net).filter(|items| !items.iter().all(is_pad)).collect();
        !self.pads.iter().all(|pad| groups.iter().any(|items| items.contains(pad)))
    }
}

/// The components of a group as they stand on the board.
pub struct Members<'a> {
    owners: HashSet<FootprintOwner>,
    /// All nets that they are on, with whether nothing else hangs on it. In order, so that the same board always gets
    /// the same copper.
    nets: BTreeMap<&'a NetName, bool>,
    /// What lies within lies among them.
    region: Option<Bounds>,
}

impl<'a> Members<'a> {
    /// Components that lie scattered over more than `most` nanometres have nothing among them.
    pub fn new(
        components: impl Iterator<Item = &'a PlacedFootprint> + Clone,
        nets: impl Iterator<Item = (&'a NetName, bool)>,
        most: i64,
    ) -> Self {
        let standing = components.clone().filter(|placed| placed.is_placed);
        let region = standing.map(|placed| Part::new(placed).bounds()).reduce(Bounds::and);
        let region = region.filter(|region| region.width().max(region.height()) <= most);
        Self {
            owners: components.map(|placed| placed.owner).collect(),
            nets: nets.collect(),
            region: region.map(|region| region.grown(BESIDE)),
        }
    }

    /// What serves nothing but these components: tracks and vias that lead to no other one, wherever they lie, and the
    /// areas among them. `copper` is that of the board without its areas.
    pub fn own(&self, state: &BoardState, copper: &Copper) -> Laid {
        self.laid(state, &self.own_items(copper))
    }

    /// The same with what lies among them and hangs on no pad, such as vias from one area to another, and beside it what
    /// leads on.
    pub fn whole(&self, state: &BoardState, copper: &Copper) -> (Laid, Vec<Bunch<'a>>) {
        let mut own = self.own_items(copper);
        let mut board = (*state.board).clone();
        board.tracks.retain(|track| self.is_among(&[track.from, track.to]));
        board.vias.retain(|via| self.is_among(&[via.at]));
        let there: HashSet<_> = items(&board.tracks, &board.vias).collect();
        let components = state.footprints.iter().filter(|placed| self.owners.contains(&placed.owner));
        let among = Copper::new(&board, &components.cloned().collect::<Vec<_>>());
        let mut bunches = Vec::new();
        for &net in self.nets.keys() {
            for joined in joined(&among, net) {
                let (pads, pieces): (Vec<_>, Vec<_>) = joined.into_iter().partition(is_pad);
                let pieces: HashSet<_> = pieces.into_iter().collect();
                if !pads.is_empty() && !pieces.is_empty() && pieces.is_disjoint(&own) {
                    bunches.push(Bunch { net, pads, laid: tracks_and_vias(state, &pieces) });
                }
            }
            own.extend(joined(copper, net).filter(|items| items.iter().all(|item| there.contains(item))).flatten());
        }
        (self.laid(state, &own), bunches)
    }

    fn laid(&self, state: &BoardState, items: &HashSet<BoardItem>) -> Laid {
        let is_own = |area: &&Arc<Area>| match area.kind.net() {
            Some(net) => self.nets.get(net).is_some_and(|is_inner| *is_inner || self.is_among(&area.outline)),
            None => self.is_among(&area.outline),
        };
        Laid { areas: state.board.areas.iter().filter(is_own).cloned().collect(), ..tracks_and_vias(state, items) }
    }

    fn own_items(&self, copper: &Copper) -> HashSet<BoardItem> {
        let is_own = |item: &BoardItem| item.owner().is_some_and(|owner| self.owners.contains(&owner));
        let own = self.nets.iter().flat_map(|(net, is_inner)| {
            joined(copper, net).filter(move |items| {
                let mut pads = items.iter().filter(|item| is_pad(item)).peekable();
                *is_inner || (pads.peek().is_some() && pads.all(is_own))
            })
        });
        own.flatten().collect()
    }

    fn is_among(&self, points: &[Point]) -> bool {
        self.region.is_some_and(|region| points.iter().all(|point| region.contains(*point)))
    }
}

fn tracks_and_vias(state: &BoardState, items: &HashSet<BoardItem>) -> Laid {
    let is_track = |track: &&Arc<Track>| items.contains(&BoardItem::Track(track.id));
    let is_via = |via: &&Arc<Via>| items.contains(&BoardItem::Via(via.id));
    Laid {
        tracks: state.board.tracks.iter().filter(is_track).cloned().collect(),
        vias: state.board.vias.iter().filter(is_via).cloned().collect(),
        areas: Vec::new(),
    }
}

/// All that touches on this net, group by group.
fn joined<'c>(copper: &'c Copper, net: &NetName) -> impl Iterator<Item = Vec<BoardItem>> + use<'c> {
    let groups = copper.groups(net).into_iter();
    groups.map(|group| group.shapes.iter().map(|shape| copper.shapes()[*shape].item).collect())
}

fn is_pad(item: &BoardItem) -> bool {
    matches!(item, BoardItem::Pad { .. })
}

fn items(tracks: &[Arc<Track>], vias: &[Arc<Via>]) -> impl Iterator<Item = BoardItem> {
    let tracks = tracks.iter().map(|track| BoardItem::Track(track.id));
    tracks.chain(vias.iter().map(|via| BoardItem::Via(via.id)))
}
