//! The open project as the design tools see it: live, or inside a script's transaction.

use std::{collections::BTreeSet, sync::Arc};

use allsmith_doc_model::{AssemblyId, BoardId, CircuitId, Command, ComponentId, DrawingId, Member};
use allsmith_electronics_state::{BoardState, CircuitState};
use allsmith_kernel_proto::Topology;
use allsmith_session::{
    Actor, ArrangeRequest, Arranged, BomRow, ChangeOutcome, ChangeRequest, CheckedItem, CircuitStep, DraftRequest,
    ElectronicParts, InterferenceReport, Problems, Session, SessionError, Snapshot, Transaction,
};

use crate::{changes::to_json, tool::Outcome};

pub trait Workspace {
    fn snapshot(&self) -> Arc<Snapshot>;
    fn topology(&self, of: Member) -> Result<Arc<Topology>, SessionError>;
    fn interference(&self, assembly: AssemblyId) -> Result<InterferenceReport, SessionError>;
    fn bill_of_materials(&self, assembly: AssemblyId) -> Result<Vec<BomRow>, SessionError>;
    fn render_drawing(&self, drawing: DrawingId) -> Outcome;
    fn circuit(&self, circuit: CircuitId) -> Result<Arc<CircuitState>, SessionError>;
    fn board(&self, board: BoardId) -> Result<Arc<BoardState>, SessionError>;
    /// What the checks say about the current version.
    fn problems(&self, item: CheckedItem) -> Result<Problems, SessionError>;
    /// Whether each change tells what the checks make of it. Inside a script, that would take too long (A134).
    fn reports_checks(&self) -> bool;
    /// Of the library and of the project itself.
    fn electronic_parts(&self) -> ElectronicParts<'_>;
    fn draft(
        &mut self,
        base_revision: u64,
        circuit: CircuitId,
        steps: Vec<CircuitStep>,
    ) -> Result<ChangeOutcome, SessionError>;
    /// Those without a place when no components are chosen.
    fn arrange(
        &mut self,
        base_revision: u64,
        board: BoardId,
        components: Option<BTreeSet<ComponentId>>,
    ) -> Result<Arranged, SessionError>;
    fn apply(&mut self, base_revision: u64, commands: Vec<Command>) -> Result<ChangeOutcome, SessionError>;
}

/// Every call is a change of its own, made as the agent.
pub struct Live<'a>(pub &'a Session);

impl Workspace for Live<'_> {
    fn snapshot(&self) -> Arc<Snapshot> {
        self.0.snapshot()
    }

    fn topology(&self, of: Member) -> Result<Arc<Topology>, SessionError> {
        self.0.topology(of)
    }

    fn interference(&self, assembly: AssemblyId) -> Result<InterferenceReport, SessionError> {
        self.0.interference(assembly)
    }

    fn bill_of_materials(&self, assembly: AssemblyId) -> Result<Vec<BomRow>, SessionError> {
        self.0.bill_of_materials(assembly)
    }

    fn render_drawing(&self, drawing: DrawingId) -> Outcome {
        to_json(&self.0.render_drawing(drawing)?)
    }

    fn circuit(&self, circuit: CircuitId) -> Result<Arc<CircuitState>, SessionError> {
        self.0.circuit(circuit)
    }

    fn board(&self, board: BoardId) -> Result<Arc<BoardState>, SessionError> {
        self.0.settled_board(board)
    }

    fn problems(&self, item: CheckedItem) -> Result<Problems, SessionError> {
        self.0.settled_problems(item)
    }

    fn reports_checks(&self) -> bool {
        true
    }

    fn electronic_parts(&self) -> ElectronicParts<'_> {
        self.0.electronic_parts()
    }

    fn draft(
        &mut self,
        base_revision: u64,
        circuit: CircuitId,
        steps: Vec<CircuitStep>,
    ) -> Result<ChangeOutcome, SessionError> {
        let base_revision = Some(base_revision);
        self.0.draft(DraftRequest { actor: Actor::Agent, base_revision, circuit, steps, label: None })
    }

    fn arrange(
        &mut self,
        base_revision: u64,
        board: BoardId,
        components: Option<BTreeSet<ComponentId>>,
    ) -> Result<Arranged, SessionError> {
        let base_revision = Some(base_revision);
        self.0.arrange(ArrangeRequest { actor: Actor::Agent, base_revision, board, components })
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

    fn topology(&self, of: Member) -> Result<Arc<Topology>, SessionError> {
        Transaction::topology(self, of)
    }

    fn interference(&self, assembly: AssemblyId) -> Result<InterferenceReport, SessionError> {
        Transaction::interference(self, assembly)
    }

    fn bill_of_materials(&self, assembly: AssemblyId) -> Result<Vec<BomRow>, SessionError> {
        Transaction::bill_of_materials(self, assembly)
    }

    fn render_drawing(&self, drawing: DrawingId) -> Outcome {
        to_json(&Transaction::render_drawing(self, drawing)?)
    }

    fn circuit(&self, circuit: CircuitId) -> Result<Arc<CircuitState>, SessionError> {
        Transaction::circuit(self, circuit)
    }

    fn board(&self, board: BoardId) -> Result<Arc<BoardState>, SessionError> {
        Transaction::board(self, board)
    }

    fn problems(&self, item: CheckedItem) -> Result<Problems, SessionError> {
        Transaction::settled_problems(self, item)
    }

    fn reports_checks(&self) -> bool {
        false
    }

    fn electronic_parts(&self) -> ElectronicParts<'_> {
        Transaction::electronic_parts(self)
    }

    fn draft(
        &mut self,
        _base_revision: u64,
        circuit: CircuitId,
        steps: Vec<CircuitStep>,
    ) -> Result<ChangeOutcome, SessionError> {
        Transaction::draft(self, circuit, &steps)
    }

    fn arrange(
        &mut self,
        _base_revision: u64,
        board: BoardId,
        components: Option<BTreeSet<ComponentId>>,
    ) -> Result<Arranged, SessionError> {
        Transaction::arrange(self, board, components.as_ref())
    }

    fn apply(&mut self, _base_revision: u64, commands: Vec<Command>) -> Result<ChangeOutcome, SessionError> {
        Transaction::apply(self, commands)
    }
}
