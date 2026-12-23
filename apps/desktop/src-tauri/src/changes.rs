//! Changes the user makes. All of them run as `Actor::User`, on the current revision.

use std::sync::Arc;

use allsmith_doc_model::{Command, PartId};
use allsmith_session::{Actor, ChangeOutcome, ChangeRequest, PartState, SessionError};
use tauri::State;

use crate::{background, state::Desktop};

#[tauri::command]
pub async fn change_apply(
    desktop: State<'_, Arc<Desktop>>,
    commands: Vec<Command>,
    label: Option<String>,
) -> Result<ChangeOutcome, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || session.apply(ChangeRequest { actor: Actor::User, base_revision: None, commands, label }))
        .await
}

/// What the commands would do to the part's sketches. Changes nothing.
#[tauri::command]
pub async fn change_preview(
    desktop: State<'_, Arc<Desktop>>,
    part: PartId,
    commands: Vec<Command>,
) -> Result<PartState, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || session.preview_sketches(part, &commands)).await
}

#[tauri::command]
pub async fn change_undo(desktop: State<'_, Arc<Desktop>>) -> Result<ChangeOutcome, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || session.undo(Actor::User, None)).await
}

#[tauri::command]
pub async fn change_redo(desktop: State<'_, Arc<Desktop>>) -> Result<ChangeOutcome, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || session.redo(Actor::User, None)).await
}

/// Stops the agent script that is holding up other edits. Its changes are rolled back.
#[tauri::command]
pub fn change_cancel_transaction(desktop: State<'_, Arc<Desktop>>) -> Result<(), SessionError> {
    desktop.projects.session()?.cancel_transaction();
    Ok(())
}
