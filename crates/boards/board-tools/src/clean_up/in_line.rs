//! Tracks that go on in one line.

use std::{
    collections::{BTreeSet, HashMap, HashSet},
    sync::Arc,
};

use allsmith_copper_geometry::{Copper, distance};
use allsmith_electronics_model::{Bounds, NetName, Patch, Point, Track, TrackId};
use allsmith_electronics_state::BoardItem;

use crate::{
    draft::Draft,
    geometry::{Line, SNAP, is_on},
    in_the_way::in_the_way,
};

/// One track that takes the place of several.
pub struct Longer {
    pub track: Arc<Track>,
    pub others: Vec<TrackId>,
}

/// Those that can be laid, and the tracks that stay in pieces because one of them would break a rule of the board.
pub fn find(draft: &Draft, nets: &BTreeSet<NetName>) -> (Vec<Longer>, Vec<BoardItem>) {
    let tracks: HashMap<BoardItem, &Track> =
        draft.state.board.tracks.iter().map(|track| (BoardItem::Track(track.id), track.as_ref())).collect();
    let mut taken: HashSet<TrackId> = HashSet::new();
    let mut found = Vec::new();
    let is_meant = |track: &&Arc<Track>| track.net.as_ref().is_some_and(|net| nets.contains(net));
    for track in draft.state.board.tracks.iter().filter(is_meant) {
        if taken.contains(&track.id) {
            continue;
        }
        let mut run = Run { tracks: vec![track], line: [track.from, track.to] };
        while run.go_on(&draft.copper, &tracks, &taken) {}
        if let [_, others @ ..] = &run.tracks[..]
            && !others.is_empty()
        {
            let others: Vec<_> = others.iter().map(|other| other.id).collect();
            taken.extend(others.iter().copied().chain([track.id]));
            let [from, to] = run.line;
            found.push(Longer { track: Arc::new(Track { from, to, ..Track::clone(track) }), others });
        }
    }
    let laid: Vec<_> = found.iter().map(|longer| Arc::clone(&longer.track)).collect();
    let obstacles = in_the_way(&draft.state, &draft.copper, &laid, &[]);
    let is_allowed = |longer: &Longer| !obstacles.contains_key(&BoardItem::Track(longer.track.id));
    let (longer, refused): (Vec<_>, Vec<_>) = found.into_iter().partition(is_allowed);
    let in_pieces = refused.into_iter().flat_map(|longer| longer.others.into_iter().chain([longer.track.id]));
    (longer, in_pieces.map(BoardItem::Track).collect())
}

/// Tracks of the same width that lie one after the other in one line.
struct Run<'a> {
    tracks: Vec<&'a Track>,
    /// From one end to the other, in the direction of the first one.
    line: Line,
}

impl<'a> Run<'a> {
    /// Adds one more track at one of its ends, if there is any.
    fn go_on(&mut self, copper: &Copper, tracks: &HashMap<BoardItem, &'a Track>, taken: &HashSet<TrackId>) -> bool {
        let first = self.tracks[0];
        let Some(around) = Bounds::of(self.line) else { return false };
        let near = copper.near(first.layer, around.grown(1)).filter_map(|shape| tracks.get(&shape.item).copied());
        let is_next = |other: &&'a Track| {
            let is_alike = other.net == first.net && other.width == first.width;
            is_alike && !taken.contains(&other.id) && self.tracks.iter().all(|track| track.id != other.id)
        };
        let next = near.filter(is_next).find_map(|other| Some((other, self.with(copper, other)?)));
        let Some((other, line)) = next else { return false };
        self.tracks.push(other);
        self.line = line;
        true
    }

    /// The whole line with this track, or none if it does not go on in it or if something else ends in between.
    fn with(&self, copper: &Copper, other: &Track) -> Option<Line> {
        let [a, b, c, d] = [self.line[0], self.line[1], other.from, other.to];
        let pairs = [[a, b], [a, c], [a, d], [c, b], [d, b], [c, d]];
        let longest = pairs.into_iter().max_by(|one, two| one[0].distance(one[1]).total_cmp(&two[0].distance(two[1])));
        let mut whole = longest?;
        if whole[0].distance(a) > whole[1].distance(a) {
            whole.reverse();
        }
        let middle = Patch { core: whole.to_vec(), radius: 0 };
        let ends = self.tracks.iter().copied().chain([other]).flat_map(|track| [track.from, track.to]);
        let is_straight = ends.into_iter().all(|end| distance(&middle, &Patch::disc(end, 0)) <= SNAP);
        let has_gap = whole[0].distance(whole[1]) > a.distance(b) + c.distance(d) + SNAP;
        let mut within = [a, b, c, d].into_iter().filter(|end| !whole.contains(end));
        (is_straight && !has_gap && within.all(|end| self.is_free(copper, other, end))).then_some(whole)
    }

    /// Whether nothing else of the net begins here.
    fn is_free(&self, copper: &Copper, other: &Track, at: Point) -> bool {
        let first = self.tracks[0];
        let is_own = |item| self.tracks.iter().copied().chain([other]).any(|track| BoardItem::Track(track.id) == item);
        let mut around = copper.near(first.layer, Bounds { min: at, max: at }).filter(|shape| shape.net == first.net);
        !around.any(|shape| match shape.item {
            BoardItem::Track(_) => !is_own(shape.item) && shape.patches[0].core.contains(&at),
            BoardItem::Via(_) | BoardItem::Pad { .. } => is_on(&shape.patches, at),
            _ => false,
        })
    }
}
