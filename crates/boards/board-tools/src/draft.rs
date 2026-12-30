use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use allsmith_copper_filler::{Ground, fill};
use allsmith_copper_geometry::Copper;
use allsmith_electronics_model::{Track, TrackId, Via};
use allsmith_electronics_state::{BoardItem, BoardState};

/// A board that a tool changes step by step before it tells what is to be done.
pub struct Draft {
    pub state: BoardState,
    pub copper: Copper,
}

impl Draft {
    pub fn new(state: &BoardState, copper: &Copper) -> Self {
        Self { state: state.clone(), copper: copper.clone() }
    }

    /// Tracks take the place of those with the same id, and vias are added. The filled areas stay as they are. Tells
    /// whether there was anything to change.
    pub fn change(&mut self, gone: &HashSet<BoardItem>, tracks: &[Arc<Track>], vias: &[Arc<Via>]) -> bool {
        if gone.is_empty() && tracks.is_empty() && vias.is_empty() {
            return false;
        }
        let changed: HashMap<TrackId, &Arc<Track>> = tracks.iter().map(|track| (track.id, track)).collect();
        let board = Arc::make_mut(&mut self.state.board);
        board.tracks.retain(|track| !gone.contains(&BoardItem::Track(track.id)));
        board.vias.retain(|via| !gone.contains(&BoardItem::Via(via.id)));
        board.vias.extend(vias.iter().cloned());
        for track in &mut board.tracks {
            if let Some(changed) = changed.get(&track.id) {
                *track = Arc::clone(changed);
            }
        }
        self.copper = Copper::new(board, &self.state.footprints).with_areas_of(&self.copper);
        true
    }

    /// Fills the areas anew and looks for what is still to be connected. Tells whether the areas are others now, and
    /// `None` as soon as the result is no longer wanted.
    pub fn settle(&mut self, is_wanted: &(dyn Fn() -> bool + Sync)) -> Option<bool> {
        let BoardState { board, outline, footprints, areas: known, .. } = &self.state;
        let areas = fill(&Ground { board, outline, footprints, copper: &self.copper }, known, is_wanted)?;
        if areas.iter().zip(known).all(|(now, before)| Arc::ptr_eq(now, before)) {
            return Some(false);
        }
        self.copper = self.copper.with_areas(&areas);
        self.state.open_connections = self.copper.open_connections();
        self.state.bare_vias = self.copper.bare_vias().clone();
        self.state.areas = areas;
        Some(true)
    }
}
