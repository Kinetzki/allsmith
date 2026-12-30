//! Tools that turn one wish of the user into a change with many parts (D146).

use std::sync::Arc;

use allsmith_doc_model::{AssemblyId, BoardId, FeatureId, InstanceId, PartId, ShapeRef, SketchEdit};
use allsmith_session::{
    Actor, BoardTool, BoardToolRequest, BoardWork, CaseChoices, CaseRequest, ExchangeRequest, Exchanged, MadeCase,
    MadePart, RepeatRequest, Repeated, Repetition, SessionError, SketchPreview, SketchTool, SketchToolRequest,
    Sketched, StandardKind, StandardPartRequest, TakeEdgesRequest, TakenEdges,
};
use tauri::State;

use crate::{background, state::Desktop};

#[tauri::command]
pub async fn tool_use_on_board(
    desktop: State<'_, Arc<Desktop>>,
    board: BoardId,
    tool: BoardTool,
) -> Result<BoardWork, SessionError> {
    let session = desktop.projects.session()?;
    let request = BoardToolRequest { actor: Actor::User, base_revision: None, board, tool };
    background::run(move || session.use_board_tool(request)).await
}

/// `points` are drawn before, for the tool to go around.
#[tauri::command]
pub async fn tool_use_in_sketch(
    desktop: State<'_, Arc<Desktop>>,
    part: PartId,
    sketch: FeatureId,
    points: Vec<SketchEdit>,
    tool: SketchTool,
) -> Result<Sketched, SessionError> {
    let session = desktop.projects.session()?;
    let request = SketchToolRequest { actor: Actor::User, base_revision: None, part, sketch, points, tool };
    background::run(move || session.use_sketch_tool(request)).await
}

/// Lets a sketch follow edges of the body, or all edges of a face.
#[tauri::command]
pub async fn tool_take_edges(
    desktop: State<'_, Arc<Desktop>>,
    part: PartId,
    sketch: FeatureId,
    shapes: Vec<ShapeRef>,
    construction: bool,
) -> Result<TakenEdges, SessionError> {
    let session = desktop.projects.session()?;
    let request = TakeEdgesRequest { actor: Actor::User, base_revision: None, part, sketch, shapes, construction };
    background::run(move || session.take_edges(request)).await
}

/// Puts another part in the place of these instances.
#[tauri::command]
pub async fn tool_exchange_part(
    desktop: State<'_, Arc<Desktop>>,
    assembly: AssemblyId,
    instances: Vec<InstanceId>,
    part: PartId,
) -> Result<Exchanged, SessionError> {
    let session = desktop.projects.session()?;
    let request = ExchangeRequest { actor: Actor::User, base_revision: None, assembly, instances, part };
    background::run(move || session.exchange_part(request)).await
}

#[tauri::command]
pub async fn tool_repeat_instance(
    desktop: State<'_, Arc<Desktop>>,
    assembly: AssemblyId,
    repetition: Repetition,
) -> Result<Repeated, SessionError> {
    let session = desktop.projects.session()?;
    let request = RepeatRequest { actor: Actor::User, base_revision: None, assembly, repetition };
    background::run(move || session.repeat_instance(request)).await
}

/// Makes a screw or what belongs to one, or finds the same one in the project.
#[tauri::command]
pub async fn tool_add_standard_part(
    desktop: State<'_, Arc<Desktop>>,
    kind: StandardKind,
    size: String,
    length: Option<f64>,
) -> Result<MadePart, SessionError> {
    let session = desktop.projects.session()?;
    let request = StandardPartRequest { actor: Actor::User, base_revision: None, kind, size, length };
    background::run(move || session.add_standard_part(request)).await
}

/// Makes two parts around a board, and an assembly in which all three stand together.
#[tauri::command]
pub async fn tool_make_case(
    desktop: State<'_, Arc<Desktop>>,
    board: BoardId,
    choices: CaseChoices,
) -> Result<MadeCase, SessionError> {
    let session = desktop.projects.session()?;
    let request = CaseRequest { actor: Actor::User, base_revision: None, board, choices };
    background::run(move || session.make_case(request)).await
}

/// What the tool would do. Changes nothing.
#[tauri::command]
pub async fn tool_preview_in_sketch(
    desktop: State<'_, Arc<Desktop>>,
    part: PartId,
    sketch: FeatureId,
    tool: SketchTool,
) -> Result<SketchPreview, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || session.view().preview_sketch_tool(part, sketch, &tool)).await
}
