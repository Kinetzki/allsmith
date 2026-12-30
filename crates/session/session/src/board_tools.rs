//! Board tools (D146): a wish such as components in a row becomes one change with all its edits.

use allsmith_board_tools::{Outcome, Remark, work_out};
use allsmith_doc_model::{BoardId, Command};
use serde::Serialize;
use ts_rs::TS;

use crate::{
    BoardToolRequest, ChangeOutcome, Session, SessionError, labels::board_tool, session::logged, writer::outcome,
};

/// What a board tool did. If nothing is `done`, there is no undo step either.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct BoardWork {
    pub outcome: ChangeOutcome,
    /// What was changed or added, by the names that scenes give them.
    pub done: Vec<String>,
    /// What the tool was asked for and did not do.
    pub left_out: Vec<Remark>,
    /// What somebody should look at now.
    pub to_check: Vec<Remark>,
    /// What nobody has looked at.
    pub not_judged: Vec<Remark>,
}

impl BoardWork {
    pub(crate) fn new(outcome: ChangeOutcome, work: Outcome) -> Self {
        let Outcome { edits: _, done, left_out, to_check, not_judged } = work;
        let done = done.iter().map(ToString::to_string).collect();
        Self { outcome, done, left_out, to_check, not_judged }
    }
}

impl Session {
    pub fn use_board_tool(&self, request: BoardToolRequest) -> Result<BoardWork, SessionError> {
        let BoardToolRequest { actor, base_revision, board, tool } = request;
        logged(actor, "use_board_tool", || {
            let mut writer = self.begin(actor, base_revision)?;
            let work = work_out(writer.model.board(board)?, &tool)?;
            let commands = commands(board, &work);
            let outcome = if commands.is_empty() {
                outcome(&writer.model, &writer.model, writer.revision, Vec::new())
            } else {
                self.change(&mut writer, actor, &commands, Some(board_tool(&tool).to_owned()))?
            };
            Ok(BoardWork::new(outcome, work))
        })
    }
}

/// None if there is nothing to do.
pub(crate) fn commands(board: BoardId, work: &Outcome) -> Vec<Command> {
    if work.edits.is_empty() { Vec::new() } else { vec![Command::EditBoard { board, edits: work.edits.clone() }] }
}
