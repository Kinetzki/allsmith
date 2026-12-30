//! A board that stays as it is while the router works on it.

use std::sync::Arc;

use allsmith_doc_model::{BoardId, CircuitId, Command};
use allsmith_electronics_model::{BoardEdit, Track, Via};
use allsmith_electronics_state::BoardState;
use serde_json::json;

use crate::{
    Actor, ChangeOutcome, ChangedItem, ErrorCode, Session, SessionError, electronics::changes, model::Model,
    session::logged,
};

/// Keeps a board and its circuit as they are (D45), until it is dropped. Everything else can still change.
pub struct Reservation {
    session: Arc<Session>,
    actor: Actor,
    state: Arc<BoardState>,
}

/// What a reservation has ended with.
#[derive(Debug, Clone)]
pub struct Laid {
    pub outcome: ChangeOutcome,
    /// With its copper areas filled anew.
    pub board: Arc<BoardState>,
}

/// What only the holder of the reservation may change.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Reserved {
    board: BoardId,
    circuit: Option<CircuitId>,
}

impl Reserved {
    pub fn check(&self, before: &Model, after: &Model) -> Result<(), SessionError> {
        let kept = [Some(ChangedItem::Board(self.board)), self.circuit.map(ChangedItem::Circuit)];
        if changes(before, after).into_iter().any(|changed| kept.contains(&Some(changed))) {
            let name = before.project.board(self.board).map_or("this board", |board| &board.name);
            let message = format!("the router is working on {name}, so neither the board nor its schematic can change");
            return Err(SessionError::new(ErrorCode::BoardBusy, message).with_details(json!({ "board": self.board })));
        }
        Ok(())
    }
}

impl Session {
    /// Waits until the copper areas of the board belong to its current version.
    pub fn reserve(
        self: &Arc<Self>,
        actor: Actor,
        base_revision: Option<u64>,
        board: BoardId,
    ) -> Result<Reservation, SessionError> {
        logged(actor, "reserve", || {
            let (model, mut reservation) = {
                let writer = self.begin(actor, base_revision)?;
                let state = Arc::clone(writer.model.board(board)?);
                self.admission().reserve(Reserved { board, circuit: state.board.circuit })?;
                (writer.model.clone(), Reservation { session: Arc::clone(self), actor, state })
            };
            reservation.state = Arc::clone(model.settled_board(board)?);
            Ok(reservation)
        })
    }
}

impl Reservation {
    /// The board, with its copper areas.
    pub fn board(&self) -> &Arc<BoardState> {
        &self.state
    }

    /// Adds the pieces to the board as one undo step, unless one of them breaks a rule. It needs no revision, because
    /// nobody else can have changed the board (A172), and agents may be locked out by now (A173).
    pub fn lay(self, label: &str, tracks: Vec<Track>, vias: Vec<Via>) -> Result<Laid, SessionError> {
        logged(self.actor, "lay on the reserved board", || {
            let board = self.state.board.id;
            let command = Command::EditBoard { board, edits: vec![BoardEdit::Lay { tracks, vias }] };
            let (outcome, model) = self.session.change_reserved(self.actor, command, label)?;
            Ok(Laid { outcome, board: Arc::clone(model.settled_board(board)?) })
        })
    }
}

impl Drop for Reservation {
    fn drop(&mut self) {
        self.session.admission().reserved = None;
    }
}
