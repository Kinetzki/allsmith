//! The open project as the design tools see it: live, or inside a script's transaction.

use std::{collections::BTreeSet, sync::Arc};

use allsmith_doc_model::{BoardId, CircuitId, Command, ComponentId, FeatureId, PartId};
use allsmith_electronics_state::BoardState;
use allsmith_session::{
    Actor, ArrangeRequest, Arranged, BoardTool, BoardToolRequest, BoardWork, ChangeOutcome, ChangeRequest, CircuitStep,
    DraftRequest, ProjectView, Session, SessionError, SketchTool, SketchToolRequest, Sketched, Transaction,
};

pub trait Workspace {
    /// As it is now. All that a tool says comes from one view, so that it fits together.
    fn view(&self) -> ProjectView<'_>;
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
    fn use_board_tool(
        &mut self,
        base_revision: u64,
        board: BoardId,
        tool: BoardTool,
    ) -> Result<BoardWork, SessionError>;
    fn use_sketch_tool(
        &mut self,
        base_revision: u64,
        part: PartId,
        sketch: FeatureId,
        tool: SketchTool,
    ) -> Result<Sketched, SessionError>;
    fn apply(&mut self, base_revision: u64, commands: Vec<Command>) -> Result<ChangeOutcome, SessionError>;
}

/// With the copper areas of its current version, except inside a script. Waiting for them after every change would take
/// too long there (A134).
pub fn board(view: &ProjectView<'_>, board: BoardId) -> Result<Arc<BoardState>, SessionError> {
    if view.is_uncommitted() { view.board(board) } else { view.settled_board(board) }
}

/// Every call is a change of its own, made as the agent.
pub struct Live<'a>(pub &'a Session);

impl Workspace for Live<'_> {
    fn view(&self) -> ProjectView<'_> {
        self.0.view()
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

    fn use_board_tool(
        &mut self,
        base_revision: u64,
        board: BoardId,
        tool: BoardTool,
    ) -> Result<BoardWork, SessionError> {
        let base_revision = Some(base_revision);
        self.0.use_board_tool(BoardToolRequest { actor: Actor::Agent, base_revision, board, tool })
    }

    fn use_sketch_tool(
        &mut self,
        base_revision: u64,
        part: PartId,
        sketch: FeatureId,
        tool: SketchTool,
    ) -> Result<Sketched, SessionError> {
        let base_revision = Some(base_revision);
        self.0.use_sketch_tool(SketchToolRequest {
            actor: Actor::Agent,
            base_revision,
            part,
            sketch,
            points: vec![],
            tool,
        })
    }

    fn apply(&mut self, base_revision: u64, commands: Vec<Command>) -> Result<ChangeOutcome, SessionError> {
        self.0.apply(ChangeRequest { actor: Actor::Agent, base_revision: Some(base_revision), commands, label: None })
    }
}

/// The transaction itself was checked against the base revision, and nobody else can change it.
impl Workspace for Transaction<'_> {
    fn view(&self) -> ProjectView<'_> {
        Transaction::view(self)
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

    fn use_board_tool(
        &mut self,
        _base_revision: u64,
        board: BoardId,
        tool: BoardTool,
    ) -> Result<BoardWork, SessionError> {
        Transaction::use_board_tool(self, board, &tool)
    }

    fn use_sketch_tool(
        &mut self,
        _base_revision: u64,
        part: PartId,
        sketch: FeatureId,
        tool: SketchTool,
    ) -> Result<Sketched, SessionError> {
        Transaction::use_sketch_tool(self, part, sketch, &tool)
    }

    fn apply(&mut self, _base_revision: u64, commands: Vec<Command>) -> Result<ChangeOutcome, SessionError> {
        Transaction::apply(self, commands)
    }
}
