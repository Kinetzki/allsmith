//! The open project as the design tools see it: live, or inside a script's transaction.

use std::sync::Arc;

use allsmith_doc_model::{AssemblyId, Command, DrawingId, PartId};
use allsmith_kernel_proto::Topology;
use allsmith_session::{
    Actor, BomRow, ChangeOutcome, ChangeRequest, Interference, Session, SessionError, Snapshot, Transaction,
};

use crate::{changes::to_json, tool::Outcome};

pub trait Workspace {
    fn snapshot(&self) -> Arc<Snapshot>;
    fn topology(&self, part: PartId) -> Result<Arc<Topology>, SessionError>;
    fn interference(&self, assembly: AssemblyId) -> Result<Vec<Interference>, SessionError>;
    fn bill_of_materials(&self, assembly: AssemblyId) -> Result<Vec<BomRow>, SessionError>;
    fn render_drawing(&self, drawing: DrawingId) -> Outcome;
    fn apply(&mut self, base_revision: u64, commands: Vec<Command>) -> Result<ChangeOutcome, SessionError>;
}

/// Every call is a change of its own, made as the agent.
pub struct Live<'a>(pub &'a Session);

impl Workspace for Live<'_> {
    fn snapshot(&self) -> Arc<Snapshot> {
        self.0.snapshot()
    }

    fn topology(&self, part: PartId) -> Result<Arc<Topology>, SessionError> {
        self.0.topology(part)
    }

    fn interference(&self, assembly: AssemblyId) -> Result<Vec<Interference>, SessionError> {
        self.0.interference(assembly)
    }

    fn bill_of_materials(&self, assembly: AssemblyId) -> Result<Vec<BomRow>, SessionError> {
        self.0.bill_of_materials(assembly)
    }

    fn render_drawing(&self, drawing: DrawingId) -> Outcome {
        to_json(&self.0.render_drawing(drawing)?)
    }

    fn apply(&mut self, base_revision: u64, commands: Vec<Command>) -> Result<ChangeOutcome, SessionError> {
        self.0.apply(ChangeRequest { actor: Actor::Agent, base_revision: Some(base_revision), commands, label: None })
    }
}

/// The transaction itself was checked against the base revision, and nobody else can change it.
impl Workspace for Transaction<'_> {
    fn snapshot(&self) -> Arc<Snapshot> {
        Transaction::snapshot(self)
    }

    fn topology(&self, part: PartId) -> Result<Arc<Topology>, SessionError> {
        Transaction::topology(self, part)
    }

    fn interference(&self, assembly: AssemblyId) -> Result<Vec<Interference>, SessionError> {
        Transaction::interference(self, assembly)
    }

    fn bill_of_materials(&self, assembly: AssemblyId) -> Result<Vec<BomRow>, SessionError> {
        Transaction::bill_of_materials(self, assembly)
    }

    fn render_drawing(&self, drawing: DrawingId) -> Outcome {
        to_json(&Transaction::render_drawing(self, drawing)?)
    }

    fn apply(&mut self, _base_revision: u64, commands: Vec<Command>) -> Result<ChangeOutcome, SessionError> {
        Transaction::apply(self, commands)
    }
}
