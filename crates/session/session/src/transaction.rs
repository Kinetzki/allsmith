//! Several changes that commit or roll back together.

use std::{
    collections::BTreeSet,
    sync::{Arc, atomic::Ordering},
    time::Instant,
};

use allsmith_board_tools::{BoardTool, work_out};
use allsmith_circuit_drafter::CircuitStep;
use allsmith_doc_model::{BoardId, CircuitId, Command, ComponentId, FeatureId, PartId};
use allsmith_sketch_tools::SketchTool;

use crate::{
    Actor, Arranged, BoardWork, ChangeOutcome, ErrorCode, Session, SessionError, Sketched, Snapshot,
    arranging::{Suggested, suggested},
    board_tools,
    drafting::{Drafted, drafted},
    model::Model,
    problems::check_may_decide,
    published::{Position, Published, snapshot},
    shape_files::NewCopies,
    sketching::{command, find, sketched},
    writer::outcome,
};

/// Its view shows what it has changed so far.
pub struct Transaction<'a> {
    pub(crate) session: &'a Session,
    actor: Actor,
    base: Arc<Published>,
    /// `None` until something was applied.
    changed: Option<Model>,
    copies: NewCopies<'a>,
    deadline: Option<Instant>,
}

impl<'a> Transaction<'a> {
    pub(crate) fn new(session: &'a Session, actor: Actor, base: Arc<Published>) -> Self {
        Self { session, actor, base, changed: None, copies: NewCopies::new(&*session.repository), deadline: None }
    }

    /// Refuses further work from `deadline` on, also in the middle of a change.
    pub fn stop_at(&mut self, deadline: Instant) {
        self.deadline = Some(deadline);
    }

    /// The copies are taken back unless somebody keeps them.
    pub(crate) fn into_changes(self) -> (Option<Model>, NewCopies<'a>) {
        (self.changed, self.copies)
    }

    pub(crate) fn check_not_cancelled(&self) -> Result<(), SessionError> {
        if self.is_cancelled() {
            return Err(SessionError::new(ErrorCode::Cancelled, "the operation was cancelled"));
        }
        Ok(())
    }

    pub(crate) fn check_may_go_on(&self) -> Result<(), SessionError> {
        if self.deadline.is_some_and(|deadline| Instant::now() >= deadline) {
            return Err(SessionError::new(ErrorCode::Cancelled, "the operation ran out of time"));
        }
        self.check_not_cancelled()
    }

    pub(crate) fn model(&self) -> &Model {
        self.changed.as_ref().unwrap_or(self.base_model())
    }

    pub(crate) fn base_model(&self) -> &Model {
        &self.base.model
    }

    pub(crate) fn base_revision(&self) -> u64 {
        self.base.snapshot.revision
    }

    /// `revision` in the outcome is the base revision until the transaction commits.
    pub fn apply(&mut self, commands: Vec<Command>) -> Result<ChangeOutcome, SessionError> {
        self.check_may_go_on()?;
        if commands.is_empty() {
            return Err(SessionError::new(ErrorCode::InvalidArgs, "there are no commands to apply"));
        }
        check_may_decide(self.actor, &commands)?;
        let commands = self.copies.make(&*self.session.library, &commands);
        let next = self.session.workshop.change(self.model(), &commands, &|| self.check_may_go_on())?;
        let outcome = outcome(self.model(), &next, self.base_revision(), Vec::new());
        self.changed = Some(next);
        Ok(outcome)
    }

    /// Like `Session::draft`, as part of this transaction.
    pub fn draft(&mut self, circuit: CircuitId, steps: &[CircuitStep]) -> Result<ChangeOutcome, SessionError> {
        self.check_may_go_on()?;
        let Drafted { commands, left_out } = drafted(&*self.session.library, self.model(), circuit, steps)?;
        Ok(ChangeOutcome { left_out, ..self.apply_any(commands)? })
    }

    /// Like `Session::arrange`, as part of this transaction.
    pub fn arrange(
        &mut self,
        board: BoardId,
        components: Option<&BTreeSet<ComponentId>>,
    ) -> Result<Arranged, SessionError> {
        self.check_may_go_on()?;
        let Suggested { commands, placed, without_room } = suggested(self.model(), board, components)?;
        Ok(Arranged { outcome: self.apply_any(commands)?, placed, without_room })
    }

    /// Like `Session::use_board_tool`, as part of this transaction.
    pub fn use_board_tool(&mut self, board: BoardId, tool: &BoardTool) -> Result<BoardWork, SessionError> {
        self.check_may_go_on()?;
        let work = work_out(self.model().board(board)?, tool)?;
        let outcome = self.apply_any(board_tools::commands(board, &work))?;
        Ok(BoardWork::new(outcome, work))
    }

    /// Like `Session::use_sketch_tool`, as part of this transaction.
    pub fn use_sketch_tool(
        &mut self,
        part: PartId,
        sketch: FeatureId,
        tool: &SketchTool,
    ) -> Result<Sketched, SessionError> {
        self.check_may_go_on()?;
        let before = find(self.model(), part, sketch)?.clone();
        let outcome = self.apply(vec![command(self.model(), part, sketch, &[], tool)?])?;
        Ok(sketched(outcome, &before, find(self.model(), part, sketch)?))
    }

    fn apply_any(&mut self, commands: Vec<Command>) -> Result<ChangeOutcome, SessionError> {
        if commands.is_empty() {
            return Ok(outcome(self.model(), self.model(), self.base_revision(), Vec::new()));
        }
        self.apply(commands)
    }

    pub(crate) fn snapshot(&self) -> Arc<Snapshot> {
        let base = &self.base.snapshot;
        let Some(model) = &self.changed else { return Arc::clone(base) };
        let (undo, redo) = (base.undo.clone(), base.redo.clone());
        let Snapshot { revision, unprotected, .. } = **base;
        Arc::new(snapshot(model, Position { revision, dirty: true, unprotected, undo, redo }))
    }

    pub fn is_cancelled(&self) -> bool {
        self.session.cancelled.load(Ordering::SeqCst)
    }
}
