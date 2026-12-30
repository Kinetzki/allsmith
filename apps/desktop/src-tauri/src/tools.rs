//! Tools that turn one wish of the user into a change with many parts (D146).

use std::sync::Arc;

use allsmith_doc_model::{BoardId, FeatureId, PartId, SketchEdit};
use allsmith_session::{
    Actor, BoardTool, BoardToolRequest, BoardWork, SessionError, SketchPreview, SketchTool, SketchToolRequest, Sketched,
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
