use std::{collections::HashSet, sync::Arc};

use allsmith_board_checker::check_new;
use allsmith_copper_geometry::Copper;
use allsmith_electronics_model::{Track, Via};
use allsmith_electronics_state::{BoardItem, BoardState};
use allsmith_specctra::Routed;

/// Pieces that can lie on the board together.
pub struct Unbroken {
    pub tracks: Vec<Track>,
    pub vias: Vec<Via>,
    pub left_out: usize,
}

/// Leaves out what breaks a rule (A142). Where only new pieces are in each other's way, some of them can stay.
pub fn without_broken(state: &BoardState, copper: &Copper, routed: Routed) -> Unbroken {
    let mut tracks: Vec<_> = routed.tracks.into_iter().map(Arc::new).collect();
    let mut vias: Vec<_> = routed.vias.into_iter().map(Arc::new).collect();
    let count = tracks.len() + vias.len();
    loop {
        let gone = to_leave_out(state, copper, &tracks, &vias);
        if gone.is_empty() {
            break;
        }
        tracks.retain(|track| !gone.contains(&BoardItem::Track(track.id)));
        vias.retain(|via| !gone.contains(&BoardItem::Via(via.id)));
    }
    Unbroken {
        left_out: count - tracks.len() - vias.len(),
        tracks: tracks.into_iter().map(Arc::unwrap_or_clone).collect(),
        vias: vias.into_iter().map(Arc::unwrap_or_clone).collect(),
    }
}

/// Those that are in the way of the board itself come first, because without them others may be fine.
fn to_leave_out(state: &BoardState, copper: &Copper, tracks: &[Arc<Track>], vias: &[Arc<Via>]) -> HashSet<BoardItem> {
    let new: HashSet<_> = tracks.iter().map(|track| BoardItem::Track(track.id)).collect();
    let new: HashSet<_> = vias.iter().map(|via| BoardItem::Via(via.id)).chain(new).collect();
    let problems = check_new(state, copper, tracks, vias);
    let of_board = |items: &[BoardItem]| items.iter().skip(1).all(|other| !new.contains(other));
    let broken: HashSet<_> =
        problems.iter().filter(|problem| of_board(&problem.items)).filter_map(|p| p.items.first().copied()).collect();
    if !broken.is_empty() {
        return broken;
    }
    let mut gone = HashSet::new();
    for problem in &problems {
        if !problem.items.iter().any(|item| gone.contains(item)) {
            gone.extend(problem.items.first());
        }
    }
    gone
}
