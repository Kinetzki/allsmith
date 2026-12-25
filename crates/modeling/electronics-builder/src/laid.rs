//! Tracks and vias that a change lays. They have to keep every rule, while those that were there may come to break one
//! (D43).

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use allsmith_copper_geometry::Copper;
use allsmith_electronics_model::{Board, TrackId, ViaId};
use allsmith_electronics_state::{BoardProblem, BoardState};

pub struct Laid {
    tracks: BTreeSet<TrackId>,
    vias: BTreeSet<ViaId>,
}

impl Laid {
    /// Those that were not there before, or not like this (A183).
    pub fn between(before: &Board, after: &Board) -> Self {
        Self {
            tracks: new_ones(&before.tracks, &after.tracks, |track| track.id),
            vias: new_ones(&before.vias, &after.vias, |via| via.id),
        }
    }

    /// What they break on the finished board, whose copper this is.
    pub fn problems(&self, state: &BoardState, copper: &Copper) -> Vec<BoardProblem> {
        if self.tracks.is_empty() && self.vias.is_empty() {
            return Vec::new();
        }
        let board = &state.board;
        let tracks: Vec<_> = board.tracks.iter().filter(|track| self.tracks.contains(&track.id)).cloned().collect();
        let vias: Vec<_> = board.vias.iter().filter(|via| self.vias.contains(&via.id)).cloned().collect();
        allsmith_board_checker::check_new(state, copper, &tracks, &vias)
    }
}

fn new_ones<T: PartialEq, Id: Ord>(before: &[Arc<T>], after: &[Arc<T>], id: impl Fn(&T) -> Id) -> BTreeSet<Id> {
    let known: BTreeMap<Id, &Arc<T>> = before.iter().map(|item| (id(item), item)).collect();
    let is_new =
        |item: &&Arc<T>| known.get(&id(item)).is_none_or(|before| !Arc::ptr_eq(before, item) && before != item);
    after.iter().filter(is_new).map(|item| id(item)).collect()
}
