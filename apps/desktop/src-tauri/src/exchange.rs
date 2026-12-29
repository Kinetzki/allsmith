//! Files in and out through the system file dialogs.

use std::{
    collections::{BTreeMap, HashSet},
    path::PathBuf,
    sync::Arc,
};

use allsmith_doc_model::{ModelRef, PartId, Project};
use allsmith_session::{
    Actor, ChangeOutcome, ErrorCode, ExportFormat, ExportRequest, ExportTarget, Exported, ImportedParts, OpenedKicad,
    Session, SessionError,
};
use tauri::{AppHandle, Runtime, State};

use crate::{
    background,
    dialogs::{self, Existing},
    state::Desktop,
};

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

/// Writes an STL file for each of these parts into the folder that `pick` returns, beside whatever is there. When files
/// with their names are, `ask` hears of all of them at once. Returns the folder, or nothing when nothing was written.
pub fn export_parts_as_user(
    session: &Session,
    parts: &[PartId],
    mut pick: impl FnMut() -> Result<Option<PathBuf>, SessionError>,
    mut ask: impl FnMut(&[&str]) -> Existing,
) -> Result<Option<PathBuf>, SessionError> {
    let files = || {
        let all = stl_files(&session.snapshot().project);
        parts.iter().map(|part| all.get(part).cloned().ok_or_else(no_longer_there)).collect::<Result<Vec<_>, _>>()
    };
    // The user does not pick a folder in vain when a part is gone.
    files()?;
    loop {
        let Some(folder) = pick()? else { return Ok(None) };
        let requests: Vec<_> = files()?
            .into_iter()
            .zip(parts)
            .map(|(file, part)| {
                let path = folder.join(file);
                ExportRequest {
                    actor: Actor::User,
                    target: ExportTarget::Model(ModelRef::Part(*part)),
                    format: ExportFormat::Stl,
                    // A file that turns up only after the question is not replaced.
                    overwrite: path.symlink_metadata().is_ok(),
                    path,
                    despite_problems: false,
                }
            })
            .collect();
        let existing: Vec<_> = requests
            .iter()
            .filter(|request| request.overwrite)
            .filter_map(|request| request.path.file_name()?.to_str())
            .collect();
        let answer = if existing.is_empty() { Existing::Replace } else { ask(&existing) };
        match answer {
            Existing::Replace => {
                session.export_all(&requests)?;
                return Ok(Some(folder));
            }
            Existing::PickAgain => {}
            Existing::Keep => return Ok(None),
        }
    }
}

/// The file of each part, called like the part. Those that would have the same name get a number. It counts all parts of
/// the project, so that a part keeps its file whichever others are exported (A556).
///
/// Names are compared in capitals, as Windows does. In small letters "ΜΕΡΟΣ" and "μεροσ" differ, and one of the two files
/// would replace the other.
pub fn stl_files(project: &Project) -> BTreeMap<PartId, String> {
    let stems = || project.parts.iter().map(|part| (part.id, dialogs::file_stem(&part.name)));
    let mut taken: HashSet<String> = stems().map(|(_, stem)| stem.to_uppercase()).collect();
    let mut given = HashSet::new();
    let files = stems().map(|(id, stem)| {
        let is_first = given.insert(stem.to_uppercase());
        let mut numbered = (2_u32..).map(|number| format!("{stem} ({number})"));
        let free = if is_first { None } else { numbered.find(|name| taken.insert(name.to_uppercase())) };
        (id, format!("{}.stl", free.unwrap_or(stem)))
    });
    files.collect()
}

/// Returns the folder with an STL file for each of these parts, or nothing when cancelled.
#[tauri::command]
pub async fn exchange_export_parts<R: Runtime>(
    app: AppHandle<R>,
    desktop: State<'_, Arc<Desktop>>,
    parts: Vec<PartId>,
) -> Result<Option<PathBuf>, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || {
        let pick = || dialogs::pick_folder_for_stl(&app);
        export_parts_as_user(&session, &parts, pick, |names| dialogs::ask_to_replace(&app, names))
    })
    .await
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
        let name = target.name(&session.snapshot().project).ok_or_else(no_longer_there)?.to_owned();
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

fn no_longer_there() -> SessionError {
    SessionError::new(ErrorCode::NotFound, "the exported item no longer exists")
}
