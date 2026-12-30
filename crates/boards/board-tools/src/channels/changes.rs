//! What becomes of a board when groups are laid out, and how that is told.

use std::{
    collections::{BTreeSet, HashSet},
    sync::Arc,
};

use allsmith_electronics_model::BoardEdit;
use allsmith_electronics_state::{BoardItem, BoardState, PlacedFootprint};

use super::{
    copper::Laid,
    layout::{Layout, stands_like},
};
use crate::{
    standing,
    words::{counted, fitting, listed},
};

pub struct Changes {
    pub moved: Vec<Arc<PlacedFootprint>>,
    /// What makes way.
    pub old: BTreeSet<BoardItem>,
    pub new: Laid,
}

impl Changes {
    /// All but the copper that leads on to other components.
    pub fn of(layouts: &[Layout]) -> Self {
        let kept: HashSet<_> = layouts.iter().flat_map(|layout| &layout.kept).collect();
        let old = layouts.iter().flat_map(|layout| &layout.old).filter(|item| !kept.contains(item));
        let mut new = Laid::default();
        layouts.iter().for_each(|layout| new.append(&layout.new));
        Self {
            moved: layouts.iter().flat_map(|layout| &layout.moved).cloned().collect(),
            old: old.copied().collect(),
            new,
        }
    }

    /// The board without the new copper. Its areas are not filled.
    pub fn without_new_copper(&self, state: &BoardState) -> BoardState {
        let mut board = (*state.board).clone();
        board.tracks.retain(|track| !self.old.contains(&BoardItem::Track(track.id)));
        board.vias.retain(|via| !self.old.contains(&BoardItem::Via(via.id)));
        board.areas.retain(|area| !self.old.contains(&BoardItem::Area(area.id)));
        let moved = |placed: &Arc<PlacedFootprint>| self.moved.iter().find(|moved| moved.owner == placed.owner);
        let footprints = state.footprints.iter().map(|placed| Arc::clone(moved(placed).unwrap_or(placed)));
        BoardState { board: board.into(), footprints: footprints.collect(), areas: Vec::new(), ..state.clone() }
    }

    pub fn done(&self) -> Vec<BoardItem> {
        self.moved.iter().map(|placed| BoardItem::Footprint(placed.owner)).chain(self.new.items()).collect()
    }

    pub fn edits(&self, state: &BoardState) -> Vec<BoardEdit> {
        let Self { moved, old, new } = self;
        let mut edits = Vec::new();
        if !old.is_empty() {
            let (mut tracks, mut vias, mut areas) = (Vec::new(), Vec::new(), Vec::new());
            for item in old {
                match item {
                    BoardItem::Track(id) => tracks.push(*id),
                    BoardItem::Via(id) => vias.push(*id),
                    BoardItem::Area(id) => areas.push(*id),
                    _ => {}
                }
            }
            let (texts, drawings, loose) = Default::default();
            edits.push(BoardEdit::Delete { tracks, vias, areas, texts, drawings, loose });
        }
        edits.extend(standing::edits(state, moved.iter().map(AsRef::as_ref)));
        if !new.tracks.is_empty() || !new.vias.is_empty() {
            let tracks = new.tracks.iter().map(|track| (**track).clone()).collect();
            edits.push(BoardEdit::Lay { tracks, vias: new.vias.iter().map(|via| (**via).clone()).collect() });
        }
        if !new.areas.is_empty() {
            let (texts, drawings, loose) = Default::default();
            let areas = new.areas.iter().map(|area| (**area).clone()).collect();
            edits.push(BoardEdit::Draw { areas, texts, drawings, loose });
        }
        edits
    }

    /// In sentences without a full stop.
    pub fn told(&self, state: &BoardState) -> Vec<String> {
        let stood = |placed: &&Arc<PlacedFootprint>| {
            state.footprint(placed.owner).is_some_and(|before| stands_like(before, placed))
        };
        let only_names = self.moved.iter().filter(stood).count();
        let components = self.moved.len() - only_names;
        let were = |count: usize| fitting(count, "was", "were");
        let mut told = Vec::new();
        if components > 0 {
            told.push(format!("{} {} moved", counted(components, "component"), were(components)));
        }
        if only_names > 0 {
            told.push(format!("the names of {} were moved", counted(only_names, "component")));
        }
        for ((count, pieces), verb) in
            [(counts(self.new.items()), "added"), (counts(self.old.iter().copied()), "removed")]
        {
            if count > 0 {
                told.push(format!("{pieces} {} {verb}", were(count)));
            }
        }
        told
    }
}

/// How many pieces of copper there are, and the same in words, such as `2 tracks and 1 via`.
pub fn counts(items: impl IntoIterator<Item = BoardItem>) -> (usize, String) {
    let [mut tracks, mut vias, mut areas] = [0; 3];
    for item in items {
        match item {
            BoardItem::Track(_) => tracks += 1,
            BoardItem::Via(_) => vias += 1,
            BoardItem::Area(_) => areas += 1,
            _ => {}
        }
    }
    let kinds = [(tracks, "track"), (vias, "via"), (areas, "area")].into_iter().filter(|(count, _)| *count > 0);
    let told: Vec<_> = kinds.map(|(count, one)| counted(count, one)).collect();
    (tracks + vias + areas, listed(&told))
}
