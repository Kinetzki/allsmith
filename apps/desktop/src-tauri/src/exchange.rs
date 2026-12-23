//! STEP import and model export through the system file dialogs.

use std::{path::PathBuf, sync::Arc};

use allsmith_doc_model::{ModelRef, PartId, Project};
use allsmith_session::{
    Actor, ChangeOutcome, ErrorCode, ExportFormat, ExportRequest, ExportTarget, Session, SessionError,
};
use tauri::{AppHandle, Runtime, State};

use crate::{background, dialogs, state::Desktop};

/// Exports as the user, who already agreed to replace the file they picked.
pub fn export_as_user(
    session: &Session,
    target: ExportTarget,
    format: ExportFormat,
    path: PathBuf,
) -> Result<String, SessionError> {
    let written = session.export(ExportRequest { actor: Actor::User, target, format, path, overwrite: true })?;
    Ok(written.to_string_lossy().into_owned())
}

/// Returns the written path, or nothing when cancelled.
#[tauri::command]
pub async fn exchange_export<R: Runtime>(
    app: AppHandle<R>,
    desktop: State<'_, Arc<Desktop>>,
    target: ExportTarget,
    format: ExportFormat,
) -> Result<Option<String>, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || {
        let name = target_name(&session.snapshot().project, target)?;
        match dialogs::pick_export_file(&app, &name, format)? {
            Some(path) => export_as_user(&session, target, format, path).map(Some),
            None => Ok(None),
        }
    })
    .await
}

/// Adds the file to `part`, or to a new part. Returns nothing when cancelled.
#[tauri::command]
pub async fn exchange_import_step<R: Runtime>(
    app: AppHandle<R>,
    desktop: State<'_, Arc<Desktop>>,
    part: Option<PartId>,
) -> Result<Option<ChangeOutcome>, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || match dialogs::pick_step_file(&app)? {
        Some(path) => session.import_step(Actor::User, None, &path, part).map(Some),
        None => Ok(None),
    })
    .await
}

fn target_name(project: &Project, target: ExportTarget) -> Result<String, SessionError> {
    let name = match target {
        ExportTarget::Model(ModelRef::Part(id)) => project.part(id).map(|part| &part.name),
        ExportTarget::Model(ModelRef::Assembly(id)) => project.assembly(id).map(|assembly| &assembly.name),
        ExportTarget::Drawing(id) => project.drawing(id).map(|drawing| &drawing.name),
    };
    name.cloned().ok_or_else(|| SessionError::new(ErrorCode::NotFound, "the exported item no longer exists"))
}
