//! Suggested places for the components of a board (D52).

use std::collections::BTreeSet;

use allsmith_doc_model::{BoardId, Command, ComponentId};
use allsmith_electronics_model::BoardEdit;
use allsmith_electronics_state::FootprintOwner;
use allsmith_placer::suggest;
use serde::Serialize;
use ts_rs::TS;

use crate::{
    ArrangeRequest, ChangeOutcome, Session, SessionError,
    labels::ARRANGE,
    model::{Model, not_found},
    session::logged,
    writer::outcome,
};

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct Arranged {
    pub outcome: ChangeOutcome,
    /// How many components have got a place.
    pub placed: usize,
    /// References of those that find no room. They stay where they were.
    pub without_room: Vec<String>,
}

pub(crate) struct Suggested {
    /// Empty when nothing gets a place.
    pub commands: Vec<Command>,
    pub placed: usize,
    pub without_room: Vec<String>,
}

impl Session {
    /// Other changes wait meanwhile, which takes 10 seconds at most (A136).
    pub fn arrange(&self, request: ArrangeRequest) -> Result<Arranged, SessionError> {
        let ArrangeRequest { actor, base_revision, board, components } = request;
        logged(actor, "arrange", || {
            let mut writer = self.begin(actor, base_revision)?;
            let Suggested { commands, placed, without_room } = suggested(&writer.model, board, components.as_ref())?;
            let outcome = if commands.is_empty() {
                outcome(&writer.model, &writer.model, writer.revision, Vec::new())
            } else {
                self.change(&mut writer, actor, &commands, Some(ARRANGE.to_owned()))?
            };
            Ok(Arranged { outcome, placed, without_room })
        })
    }
}

pub(crate) fn suggested(
    model: &Model,
    board: BoardId,
    chosen: Option<&BTreeSet<ComponentId>>,
) -> Result<Suggested, SessionError> {
    let state = model.board(board)?;
    let footprint = |id| state.footprints.iter().find(|placed| placed.owner == FootprintOwner::Component(id));
    if let Some(unknown) = chosen.into_iter().flatten().find(|id| footprint(**id).is_none()) {
        return Err(not_found("component", unknown));
    }
    let circuit = state.board.circuit.map(|id| model.circuit(id)).transpose()?;
    let suggestion = suggest(state, circuit.map(|state| &*state.circuit), chosen);
    let placed = suggestion.placements.len();
    let edits: Vec<_> = suggestion.placements.into_iter().map(|placement| BoardEdit::Place { placement }).collect();
    let commands = if edits.is_empty() { Vec::new() } else { vec![Command::EditBoard { board, edits }] };
    let without_room = suggestion.without_room.into_iter().filter_map(footprint);
    Ok(Suggested { commands, placed, without_room: without_room.map(|placed| placed.reference.clone()).collect() })
}
