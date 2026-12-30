//! The open project as the design tools see it: live, or inside a script's transaction.

use std::{collections::BTreeSet, sync::Arc};

use allsmith_doc_model::{
    AssemblyId, BoardId, CircuitId, Command, ComponentId, FeatureId, InstanceId, PartId, ShapeRef,
};
use allsmith_electronics_state::BoardState;
use allsmith_session::{
    Actor, ArrangeRequest, Arranged, BoardTool, BoardToolRequest, BoardWork, CaseChoices, CaseRequest, ChangeOutcome,
    ChangeRequest, CircuitStep, DraftRequest, DxfInsertion, ExchangeRequest, Exchanged, InsertDxfRequest, InsertedDxf,
    MadeCase, MadePart, ProjectView, RepeatRequest, Repeated, Repetition, Session, SessionError, SketchTool,
    SketchToolRequest, Sketched, StandardKind, StandardPartRequest, TakeEdgesRequest, TakenEdges, Transaction,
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
    /// Edges, or faces for all of their edges.
    fn take_edges(
        &mut self,
        base_revision: u64,
        part: PartId,
        sketch: FeatureId,
        shapes: &[ShapeRef],
        construction: bool,
    ) -> Result<TakenEdges, SessionError>;
    fn insert_dxf(
        &mut self,
        base_revision: u64,
        part: PartId,
        sketch: FeatureId,
        insertion: &DxfInsertion,
    ) -> Result<InsertedDxf, SessionError>;
    fn exchange_part(
        &mut self,
        base_revision: u64,
        assembly: AssemblyId,
        instances: Vec<InstanceId>,
        part: PartId,
    ) -> Result<Exchanged, SessionError>;
    fn repeat_instance(
        &mut self,
        base_revision: u64,
        assembly: AssemblyId,
        repetition: Repetition,
    ) -> Result<Repeated, SessionError>;
    fn add_standard_part(
        &mut self,
        base_revision: u64,
        kind: StandardKind,
        size: &str,
        length: Option<f64>,
    ) -> Result<MadePart, SessionError>;
    fn make_case(&mut self, base_revision: u64, board: BoardId, choices: CaseChoices)
    -> Result<MadeCase, SessionError>;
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

    fn take_edges(
        &mut self,
        base_revision: u64,
        part: PartId,
        sketch: FeatureId,
        shapes: &[ShapeRef],
        construction: bool,
    ) -> Result<TakenEdges, SessionError> {
        let (base_revision, shapes) = (Some(base_revision), shapes.to_vec());
        self.0.take_edges(TakeEdgesRequest { actor: Actor::Agent, base_revision, part, sketch, shapes, construction })
    }

    fn insert_dxf(
        &mut self,
        base_revision: u64,
        part: PartId,
        sketch: FeatureId,
        insertion: &DxfInsertion,
    ) -> Result<InsertedDxf, SessionError> {
        let (base_revision, insertion) = (Some(base_revision), insertion.clone());
        self.0.insert_dxf(InsertDxfRequest { actor: Actor::Agent, base_revision, part, sketch, insertion })
    }

    fn exchange_part(
        &mut self,
        base_revision: u64,
        assembly: AssemblyId,
        instances: Vec<InstanceId>,
        part: PartId,
    ) -> Result<Exchanged, SessionError> {
        let base_revision = Some(base_revision);
        self.0.exchange_part(ExchangeRequest { actor: Actor::Agent, base_revision, assembly, instances, part })
    }

    fn repeat_instance(
        &mut self,
        base_revision: u64,
        assembly: AssemblyId,
        repetition: Repetition,
    ) -> Result<Repeated, SessionError> {
        let base_revision = Some(base_revision);
        self.0.repeat_instance(RepeatRequest { actor: Actor::Agent, base_revision, assembly, repetition })
    }

    fn add_standard_part(
        &mut self,
        base_revision: u64,
        kind: StandardKind,
        size: &str,
        length: Option<f64>,
    ) -> Result<MadePart, SessionError> {
        let (base_revision, size) = (Some(base_revision), size.to_owned());
        self.0.add_standard_part(StandardPartRequest { actor: Actor::Agent, base_revision, kind, size, length })
    }

    fn make_case(
        &mut self,
        base_revision: u64,
        board: BoardId,
        choices: CaseChoices,
    ) -> Result<MadeCase, SessionError> {
        self.0.make_case(CaseRequest { actor: Actor::Agent, base_revision: Some(base_revision), board, choices })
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

    fn take_edges(
        &mut self,
        _base_revision: u64,
        part: PartId,
        sketch: FeatureId,
        shapes: &[ShapeRef],
        construction: bool,
    ) -> Result<TakenEdges, SessionError> {
        Transaction::take_edges(self, part, sketch, shapes, construction)
    }

    fn insert_dxf(
        &mut self,
        _base_revision: u64,
        part: PartId,
        sketch: FeatureId,
        insertion: &DxfInsertion,
    ) -> Result<InsertedDxf, SessionError> {
        Transaction::insert_dxf(self, part, sketch, insertion)
    }

    fn exchange_part(
        &mut self,
        _base_revision: u64,
        assembly: AssemblyId,
        instances: Vec<InstanceId>,
        part: PartId,
    ) -> Result<Exchanged, SessionError> {
        Transaction::exchange_part(self, assembly, &instances, part)
    }

    fn repeat_instance(
        &mut self,
        _base_revision: u64,
        assembly: AssemblyId,
        repetition: Repetition,
    ) -> Result<Repeated, SessionError> {
        Transaction::repeat_instance(self, assembly, &repetition)
    }

    fn add_standard_part(
        &mut self,
        _base_revision: u64,
        kind: StandardKind,
        size: &str,
        length: Option<f64>,
    ) -> Result<MadePart, SessionError> {
        Transaction::add_standard_part(self, kind, size, length)
    }

    fn make_case(
        &mut self,
        _base_revision: u64,
        board: BoardId,
        choices: CaseChoices,
    ) -> Result<MadeCase, SessionError> {
        Transaction::make_case(self, board, &choices)
    }

    fn apply(&mut self, _base_revision: u64, commands: Vec<Command>) -> Result<ChangeOutcome, SessionError> {
        Transaction::apply(self, commands)
    }
}
