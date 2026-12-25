//! Several changes that commit or roll back together.

use std::{
    collections::BTreeSet,
    sync::{Arc, atomic::Ordering},
    time::Instant,
};

use allsmith_circuit_drafter::CircuitStep;
use allsmith_doc_model::{AssemblyId, BoardId, CircuitId, Command, ComponentId, DrawingId, Member, PartId};
use allsmith_electronics_state::{BoardState, CircuitState};
use allsmith_kernel_proto::Topology;
use allsmith_rebuilder::ShownBody;
use allsmith_sheet_model::RenderedSheet;

use crate::{
    Actor, Arranged, BomRow, ChangeOutcome, CheckedItem, ErrorCode, InterferenceReport, Problems, Session,
    SessionError, Snapshot,
    arranging::{Suggested, suggested},
    drafting::drafted,
    model::Model,
    problems::check_may_decide,
    published::{Position, Published, snapshot},
    queries,
    shape_files::NewCopies,
    writer::outcome,
};

/// Reads see the transaction's own uncommitted changes.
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

    fn check_may_go_on(&self) -> Result<(), SessionError> {
        if self.deadline.is_some_and(|deadline| Instant::now() >= deadline) {
            return Err(SessionError::new(ErrorCode::Cancelled, "the operation ran out of time"));
        }
        self.check_not_cancelled()
    }

    pub(crate) fn model(&self) -> &Model {
        self.changed.as_ref().unwrap_or(&self.base.model)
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
        let outcome = outcome(self.model(), &next, self.base.snapshot.revision, Vec::new());
        self.changed = Some(next);
        Ok(outcome)
    }

    /// Like `Session::draft`, as part of this transaction.
    pub fn draft(&mut self, circuit: CircuitId, steps: &[CircuitStep]) -> Result<ChangeOutcome, SessionError> {
        self.check_may_go_on()?;
        let commands = drafted(&*self.session.library, self.model(), circuit, steps)?;
        self.apply_any(commands)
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

    fn apply_any(&mut self, commands: Vec<Command>) -> Result<ChangeOutcome, SessionError> {
        if commands.is_empty() {
            return Ok(outcome(self.model(), self.model(), self.base.snapshot.revision, Vec::new()));
        }
        self.apply(commands)
    }

    pub fn snapshot(&self) -> Arc<Snapshot> {
        let base = &self.base.snapshot;
        let Some(model) = &self.changed else { return Arc::clone(base) };
        let (undo, redo) = (base.undo.clone(), base.redo.clone());
        let Snapshot { revision, unprotected, .. } = **base;
        Arc::new(snapshot(model, Position { revision, dirty: true, unprotected, undo, redo }))
    }

    pub fn topology(&self, of: impl Into<Member>) -> Result<Arc<Topology>, SessionError> {
        self.model().topology(of.into())
    }

    pub fn bodies(&self, part: PartId) -> Result<Arc<Vec<ShownBody>>, SessionError> {
        self.model().bodies(part)
    }

    /// Like `Session::interference`, for what the transaction has changed so far.
    pub fn interference(&self, assembly: AssemblyId) -> Result<InterferenceReport, SessionError> {
        self.check_may_go_on()?;
        let workshop = &self.session.workshop;
        let _question = workshop.loader.own_question();
        workshop.loader.want(self.model());
        let model = || workshop.with_loaded_shapes(self.model());
        let is_enough = || !model().is_waiting_for_shapes(assembly);
        let waited = workshop.loader.wait(&is_enough, &|| self.check_may_go_on());
        let report = waited.and_then(|()| queries::interference(workshop, &model(), assembly));
        workshop.loader.want(&self.base.model);
        report
    }

    pub fn bill_of_materials(&self, assembly: AssemblyId) -> Result<Vec<BomRow>, SessionError> {
        self.model().bill_of_materials(assembly)
    }

    pub fn render_drawing(&self, drawing: DrawingId) -> Result<RenderedSheet, SessionError> {
        self.check_may_go_on()?;
        let workshop = &self.session.workshop;
        queries::render_drawing(workshop, &workshop.with_loaded_shapes(self.model()), drawing)
    }

    pub fn circuit(&self, circuit: CircuitId) -> Result<Arc<CircuitState>, SessionError> {
        self.model().circuit(circuit).cloned()
    }

    pub fn board(&self, board: BoardId) -> Result<Arc<BoardState>, SessionError> {
        self.model().board(board).cloned()
    }

    /// Waits until they belong to what the transaction has changed so far.
    pub fn settled_problems(&self, item: CheckedItem) -> Result<Problems, SessionError> {
        if let CheckedItem::Board(board) = item {
            self.model().settle(board, &|| self.check_may_go_on().is_ok())?;
        }
        self.check_may_go_on()?;
        self.model().problems(item, Model::board)
    }

    pub fn is_cancelled(&self) -> bool {
        self.session.cancelled.load(Ordering::SeqCst)
    }
}
