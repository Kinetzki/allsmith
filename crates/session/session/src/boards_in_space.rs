//! What is worked out for a board when somebody looks at it, and not before (A517).

use std::{
    collections::BTreeMap,
    panic::{UnwindSafe, catch_unwind},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Instant,
};

use allsmith_board_solid::{BoardSolid, Shapes};
use allsmith_doc_model::BoardId;
use allsmith_electronics_state::BoardState;
use allsmith_mesh_data::{SceneShape, ShapeKey};

use crate::{
    SessionError,
    model::Model,
    solids::{SolidOrReason, solid},
};

/// The last of everything for each board, so that whatever looks as before is neither made nor sent again.
#[derive(Default)]
pub(crate) struct BoardsInSpace(Mutex<BTreeMap<BoardId, Arc<Last>>>);

/// Whoever asks for the same as somebody else at the moment waits for that answer.
#[derive(Default)]
struct Last {
    /// Of the board by itself.
    solid: Mutex<Option<Arc<BoardSolid>>>,
    painted: Mutex<Option<Painted>>,
}

/// A plate that looks as on the finished board (D101), and what it was painted from.
struct Painted {
    plate: ShapeKey,
    state: Arc<BoardState>,
    shape: Arc<SceneShape>,
}

impl BoardsInSpace {
    /// The body of a board with the 3D shapes that are loaded by now.
    pub fn of(&self, model: &Model, board: BoardId, shapes: &Shapes) -> Result<SolidOrReason, SessionError> {
        let version = model.board_version(board)?;
        let last = self.last(model, board);
        let mut last = lock(&last.solid);
        let in_assemblies = model.built.solids.get(&board).and_then(|solid| solid.as_ref().ok());
        let solid = solid(board, version, shapes, in_assemblies.or(last.as_ref()));
        if let Ok(solid) = &solid {
            *last = Some(Arc::clone(solid));
        }
        Ok(solid)
    }

    /// The plate of a board with everything on it that is seen from outside.
    pub fn painted(&self, model: &Model, solid: &BoardSolid) -> Arc<SceneShape> {
        let (board, plate) = (solid.plate.board(), &solid.plate.solid.shape);
        let Ok(version) = model.board_version(board) else { return Arc::clone(plate) };
        let state = version.state();
        let last = self.last(model, board);
        let mut last = lock(&last.painted);
        if let Some(last) = last.as_ref().filter(|last| last.shows(plate, state)) {
            return Arc::clone(&last.shape);
        }
        let shape = paint(plate, || allsmith_board_surface::painted(plate, state));
        *last = Some(Painted { plate: plate.key(), state: Arc::clone(state), shape: Arc::clone(&shape) });
        shape
    }

    /// A board that is gone takes its share with it.
    fn last(&self, model: &Model, board: BoardId) -> Arc<Last> {
        let mut boards = lock(&self.0);
        boards.retain(|id, _| model.built.electronics.boards.contains_key(id));
        Arc::clone(boards.entry(board).or_default())
    }
}

impl Painted {
    /// Whether this is still what the board looks like. Areas that were worked out again and turned out as before are the
    /// same ones.
    fn shows(&self, plate: &SceneShape, state: &BoardState) -> bool {
        let BoardState { board, footprints, areas, bare_vias, .. } = &*self.state;
        self.plate == plate.key()
            && Arc::ptr_eq(board, &state.board)
            && are_same(footprints, &state.footprints)
            && are_same(areas, &state.areas)
            && *bare_vias == state.bare_vias
    }
}

fn are_same<T>(before: &[Arc<T>], now: &[Arc<T>]) -> bool {
    before.len() == now.len() && before.iter().zip(now).all(|(before, now)| Arc::ptr_eq(before, now))
}

/// Files can bring any outlines with them. Where they make the work fail, the plate stays plain.
fn paint(plate: &Arc<SceneShape>, work: impl FnOnce() -> Arc<SceneShape> + UnwindSafe) -> Arc<SceneShape> {
    let started = Instant::now();
    let Ok(shape) = catch_unwind(work) else {
        tracing::error!("a board cannot be painted");
        return Arc::clone(plate);
    };
    let triangles = shape.mesh().indices.len() / 3;
    tracing::info!(triangles, elapsed = ?started.elapsed(), "painted a board");
    shape
}

/// What it holds is whole even after a panic, because it is only ever replaced.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t_session_76_a_plate_that_cannot_be_painted_stays_plain() {
        let plate = Arc::new(SceneShape::new(Default::default(), Vec::new()));
        assert!(Arc::ptr_eq(&paint(&plate, || panic!("an outline that nobody thought of")), &plate));
    }
}
