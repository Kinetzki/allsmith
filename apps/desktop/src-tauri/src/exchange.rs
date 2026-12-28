//! Files in and out through the system file dialogs.

use std::{path::PathBuf, sync::Arc};

use allsmith_doc_model::{ModelRef, PartId, Project};
use allsmith_session::{
    Actor, ChangeOutcome, ErrorCode, ExportFormat, ExportRequest, ExportTarget, Exported, ImportedParts, OpenedKicad,
    Session, SessionError,
};
use tauri::{AppHandle, Runtime, State};

use crate::{background, dialogs, state::Desktop};

/// Exports as the user, who already agreed to replace the file they picked. A folder is replaced only if nobody else has
/// written into it.
pub fn export_as_user(
    session: &Session,
    target: ExportTarget,
    format: ExportFormat,
    path: PathBuf,
    despite_problems: bool,
) -> Result<Exported, SessionError> {
    let (actor, overwrite) = (Actor::User, true);
    session.export(ExportRequest { actor, target, format, path, overwrite, despite_problems })
}

/// Returns what was written, or nothing when cancelled. A board with errors is refused before the user has to pick a
/// file, unless they want its files `despite_problems`.
#[tauri::command]
pub async fn exchange_export<R: Runtime>(
    app: AppHandle<R>,
    desktop: State<'_, Arc<Desktop>>,
    target: ExportTarget,
    format: ExportFormat,
    despite_problems: bool,
) -> Result<Option<Exported>, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || {
        let name = target_name(&session.snapshot().project, target)?;
        match (target, format) {
            (ExportTarget::Board(board), ExportFormat::Fabrication) if !despite_problems => {
                session.view().check_factory_files(board)?;
            }
            (ExportTarget::Board(board), ExportFormat::Jlcpcb) => {
                session.view().check_files_for_jlcpcb(board, despite_problems)?;
            }
            _ => {}
        }
        match dialogs::pick_export(&app, &name, format)? {
            Some(path) => export_as_user(&session, target, format, path, despite_problems).map(Some),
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

/// Adds a project of KiCad to the open one. Returns nothing when cancelled.
#[tauri::command]
pub async fn exchange_open_kicad<R: Runtime>(
    app: AppHandle<R>,
    desktop: State<'_, Arc<Desktop>>,
) -> Result<Option<OpenedKicad>, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || match dialogs::pick_kicad_project(&app)? {
        Some(path) => session.open_kicad(Actor::User, None, &path).map(Some),
        None => Ok(None),
    })
    .await
}

/// Adds the symbols or the footprint of one file to the project. Returns nothing when cancelled.
#[tauri::command]
pub async fn exchange_import_parts<R: Runtime>(
    app: AppHandle<R>,
    desktop: State<'_, Arc<Desktop>>,
) -> Result<Option<ImportedParts>, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || match dialogs::pick_kicad_part(&app)? {
        Some(path) => session.import_parts(Actor::User, None, &path).map(Some),
        None => Ok(None),
    })
    .await
}

fn target_name(project: &Project, target: ExportTarget) -> Result<String, SessionError> {
    let name = match target {
        ExportTarget::Model(ModelRef::Part(id)) => project.part(id).map(|part| &part.name),
        ExportTarget::Model(ModelRef::Assembly(id)) => project.assembly(id).map(|assembly| &assembly.name),
        ExportTarget::Drawing(id) => project.drawing(id).map(|drawing| &drawing.name),
        ExportTarget::Circuit(id) => project.circuit(id).map(|circuit| &circuit.name),
        ExportTarget::Board(id) => project.board(id).map(|board| &board.name),
    };
    name.cloned().ok_or_else(|| SessionError::new(ErrorCode::NotFound, "the exported item no longer exists"))
}
