use std::{
    sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, TryLockError},
    thread,
    time::Duration,
};

use allsmith_board_checker::TooFine;
use allsmith_copper_filler::{Ground, fill};
use allsmith_copper_geometry::Copper;
use allsmith_electronics_model::{CopperLayer, Length};
use allsmith_electronics_state::{BoardProblem, BoardState};

use crate::{
    accepted::annotate_board,
    board::Fresh,
    outline::{Curves, Drawn},
};

/// How often somebody who waits for the work of another one makes sure that the result is still wanted.
const LOOK: Duration = Duration::from_millis(5);

/// A board in one version of the project. What takes longer is worked out later, by whoever asks for it first.
#[derive(Debug)]
pub struct BoardVersion {
    /// With the areas and problems of an earlier version.
    fresh: Arc<BoardState>,
    edge: Curves,
    drawn: Option<Drawn>,
    /// Working it out takes longest of all on a large board, so whoever needs it shares it. Only the current version
    /// keeps it, because it takes megabytes and the history of changes keeps many versions.
    copper: Mutex<Option<Copper>>,
    /// They can only be found with the whole project at hand.
    broken_links: Vec<BoardProblem>,
    settled: OnceLock<Arc<BoardState>>,
    /// Locked by whoever works on it.
    at_work: Mutex<()>,
}

impl BoardVersion {
    pub(crate) fn new(fresh: Fresh, drawn: Option<Drawn>, broken_links: Vec<BoardProblem>) -> Self {
        let Fresh { state, copper, edge } = fresh;
        let (fresh, copper) = (Arc::new(state), Mutex::new(Some(copper)));
        Self { fresh, edge, drawn, copper, broken_links, settled: OnceLock::new(), at_work: Mutex::default() }
    }

    /// The outline in exact curves, or why the board cannot be a solid body.
    pub fn edge(&self) -> &Curves {
        &self.edge
    }

    /// What the sketch gave that the board follows. `None` when it follows none.
    pub(crate) fn drawn(&self) -> Option<&Drawn> {
        self.drawn.as_ref()
    }

    /// As complete as it is by now.
    pub fn state(&self) -> &Arc<BoardState> {
        self.settled.get().unwrap_or(&self.fresh)
    }

    /// With the areas that are known by now. `None` once there is a later version (`ElectronicsState::make_way`).
    pub(crate) fn kept_copper(&self) -> Option<Copper> {
        self.copper.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// With whatever areas.
    pub fn copper(&self) -> Copper {
        self.kept_copper().unwrap_or_else(|| Copper::new(&self.fresh.board, &self.fresh.footprints))
    }

    /// What a manufacturer cannot make who needs at least this width for tracks and gaps on each layer.
    pub fn finer_than(&self, least: &dyn Fn(CopperLayer) -> Length) -> TooFine {
        allsmith_board_checker::finer_than(self.state(), &self.copper(), least)
    }

    pub(crate) fn forget_copper(&self) {
        *self.copper.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }

    /// With the areas and problems that belong to this version. Waits for anyone who already works on them. `None` as
    /// soon as the result is no longer wanted.
    pub fn settle(&self, is_wanted: &(dyn Fn() -> bool + Sync)) -> Option<&Arc<BoardState>> {
        let _at_work = self.turn(is_wanted)?;
        if self.settled.get().is_none() {
            let settled = Arc::new(self.worked_out(is_wanted)?);
            return Some(self.settled.get_or_init(|| settled));
        }
        self.settled.get()
    }

    fn turn(&self, is_wanted: &dyn Fn() -> bool) -> Option<MutexGuard<'_, ()>> {
        loop {
            match self.at_work.try_lock() {
                Ok(turn) => return Some(turn),
                // Whoever panicked at it has left nothing half done.
                Err(TryLockError::Poisoned(turn)) => return Some(turn.into_inner()),
                Err(TryLockError::WouldBlock) if is_wanted() => thread::sleep(LOOK),
                Err(TryLockError::WouldBlock) => return None,
            }
        }
    }

    fn worked_out(&self, is_wanted: &(dyn Fn() -> bool + Sync)) -> Option<BoardState> {
        let BoardState { board, outline, footprints, areas: known, .. } = &*self.fresh;
        let copper = self.copper();
        let areas = fill(&Ground { board, outline, footprints, copper: &copper }, known, is_wanted)?;
        let copper = copper.with_areas(&areas);
        if let Some(kept) = &mut *self.copper.lock().unwrap_or_else(PoisonError::into_inner) {
            *kept = copper.clone();
        }
        let mut state = BoardState {
            board: Arc::clone(board),
            outline: outline.clone(),
            footprints: footprints.clone(),
            open_connections: copper.open_connections(),
            areas,
            bare_vias: copper.bare_vias().clone(),
            problems: self.broken_links.clone(),
            is_settled: true,
        };
        if !is_wanted() {
            return None;
        }
        let found = allsmith_board_checker::check(&state, &copper);
        state.problems.extend(found);
        annotate_board(&mut state);
        Some(state)
    }
}
