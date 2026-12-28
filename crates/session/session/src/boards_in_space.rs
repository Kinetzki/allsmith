//! Boards that somebody looks at by themselves (A517).

use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use allsmith_board_solid::{BoardSolid, Shapes};
use allsmith_doc_model::BoardId;

use crate::{
    SessionError,
    model::Model,
    solids::{SolidOrReason, solid},
};

type LastSolid = Arc<Mutex<Option<Arc<BoardSolid>>>>;

/// The last body of each, so that whatever looks as before is neither made nor sent again.
#[derive(Default)]
pub(crate) struct BoardsInSpace(Mutex<BTreeMap<BoardId, LastSolid>>);

impl BoardsInSpace {
    /// The body of a board with the 3D shapes that are loaded by now. Whoever asks for the same board meanwhile waits
    /// for this answer.
    pub fn of(&self, model: &Model, board: BoardId, shapes: &Shapes) -> Result<SolidOrReason, SessionError> {
        let version = model.board_version(board)?;
        let last = self.last(model, board);
        let mut last = lock(&last);
        let in_assemblies = model.built.solids.get(&board).and_then(|solid| solid.as_ref().ok());
        let solid = solid(board, version, shapes, in_assemblies.or(last.as_ref()));
        if let Ok(solid) = &solid {
            *last = Some(Arc::clone(solid));
        }
        Ok(solid)
    }

    /// A board that is gone takes its share with it.
    fn last(&self, model: &Model, board: BoardId) -> LastSolid {
        let mut boards = lock(&self.0);
        boards.retain(|id, _| model.built.electronics.boards.contains_key(id));
        Arc::clone(boards.entry(board).or_default())
    }
}

/// What it holds is whole even after a panic, because it is only ever replaced.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
