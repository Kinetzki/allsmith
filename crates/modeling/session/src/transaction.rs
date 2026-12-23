//! Several changes that commit or roll back together.

use std::{
    sync::{Arc, atomic::Ordering},
    time::Instant,
};

use allsmith_doc_model::{AssemblyId, Command, DrawingId, PartId};
use allsmith_kernel_proto::{BodyMesh, Topology};
use allsmith_sheet_model::RenderedSheet;

use crate::{
    BomRow, ChangeOutcome, ErrorCode, Interference, Session, SessionError, Snapshot,
    model::Model,
    published::{Position, Published, snapshot},
    queries,
    writer::outcome,
};

/// Reads see the transaction's own uncommitted changes.
pub struct Transaction<'a> {
    session: &'a Session,
    base: Arc<Published>,
    /// `None` until something was applied.
    changed: Option<Model>,
    deadline: Option<Instant>,
}

impl<'a> Transaction<'a> {
    pub(crate) fn new(session: &'a Session, base: Arc<Published>) -> Self {
        Self { session, base, changed: None, deadline: None }
    }

    /// Refuses further work from `deadline` on, also in the middle of a change.
    pub fn stop_at(&mut self, deadline: Instant) {
        self.deadline = Some(deadline);
    }

    pub(crate) fn into_changed_model(self) -> Option<Model> {
        self.changed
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

    fn model(&self) -> &Model {
        self.changed.as_ref().unwrap_or(&self.base.model)
    }

    /// `revision` in the outcome is the base revision until the transaction commits.
    pub fn apply(&mut self, commands: Vec<Command>) -> Result<ChangeOutcome, SessionError> {
        self.check_may_go_on()?;
        if commands.is_empty() {
            return Err(SessionError::new(ErrorCode::InvalidArgs, "there are no commands to apply"));
        }
        let next = self.session.workshop.change(self.model(), &commands, &|| self.check_may_go_on())?;
        let outcome = outcome(self.model(), &next, self.base.snapshot.revision, Vec::new());
        self.changed = Some(next);
        Ok(outcome)
    }

    pub fn snapshot(&self) -> Arc<Snapshot> {
        let base = &self.base.snapshot;
        let Some(model) = &self.changed else { return Arc::clone(base) };
        let (undo, redo) = (base.undo.clone(), base.redo.clone());
        let Snapshot { revision, unprotected, .. } = **base;
        Arc::new(snapshot(model, Position { revision, dirty: true, unprotected, undo, redo }))
    }

    pub fn topology(&self, part: PartId) -> Result<Arc<Topology>, SessionError> {
        self.model().topology(part)
    }

    pub fn meshes(&self, part: PartId) -> Result<Arc<Vec<BodyMesh>>, SessionError> {
        self.model().meshes(part)
    }

    pub fn interference(&self, assembly: AssemblyId) -> Result<Vec<Interference>, SessionError> {
        self.check_may_go_on()?;
        queries::interference(&self.session.workshop, self.model(), assembly)
    }

    pub fn bill_of_materials(&self, assembly: AssemblyId) -> Result<Vec<BomRow>, SessionError> {
        self.model().bill_of_materials(assembly)
    }

    pub fn render_drawing(&self, drawing: DrawingId) -> Result<RenderedSheet, SessionError> {
        self.check_may_go_on()?;
        queries::render_drawing(&self.session.workshop, self.model(), drawing)
    }

    pub fn is_cancelled(&self) -> bool {
        self.session.cancelled.load(Ordering::SeqCst)
    }
}
