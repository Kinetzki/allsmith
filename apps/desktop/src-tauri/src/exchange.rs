//! Files in and out through the system file dialogs.

use std::{
    collections::{BTreeMap, HashSet},
    path::PathBuf,
    sync::Arc,
};

use allsmith_doc_model::{ExportItem, FootprintId, PartId, Project};
use allsmith_electronics_model::{Axis, LibraryRef};
use allsmith_session::{
    Actor, ChangeOutcome, CuttingFile, CuttingRequest, ErrorCode, ExportFormat, ExportRequest, ExportTarget, Exported,
    FlatShape, ImportedParts, OpenedKicad, PlacedShape, PrintingFile, PrintingRequest, Session, SessionError,
    ShapeRequest, ShapeTurn, SimilarRequest,
};
use serde::Serialize;
use tauri::{AppHandle, Runtime, State};
use ts_rs::TS;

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

/// What came of exporting several things.
#[derive(Debug, Serialize, TS)]
#[ts(export, export_to = "desktop/")]
pub struct ExportedAll {
    pub folder: PathBuf,
    /// For each of them, in the order in which they were asked for.
    pub exported: Vec<Exported>,
}

/// Writes a file or folder for each of these into the folder that `pick` returns, beside whatever is there. When some
/// with the same names are, `ask` hears of all of them at once. Returns nothing when nothing was written.
pub fn export_all_as_user(
    session: &Session,
    items: &[ExportItem],
    format: ExportFormat,
    despite_problems: bool,
    mut pick: impl FnMut() -> Result<Option<PathBuf>, SessionError>,
    mut ask: impl FnMut(&[&str]) -> Existing,
) -> Result<Option<ExportedAll>, SessionError> {
    let targets: Vec<_> = items.iter().copied().map(ExportTarget::from).collect();
    let names = || {
        let all = export_names(&session.snapshot().project, format);
        items.iter().map(|item| all.get(item).cloned().ok_or_else(no_longer_there)).collect::<Result<Vec<_>, _>>()
    };
    // The user does not pick a folder in vain.
    names()?;
    session.view().check_exports(&targets, format, despite_problems)?;
    loop {
        let Some(folder) = pick()? else { return Ok(None) };
        let requests: Vec<_> = names()?
            .into_iter()
            .zip(&targets)
            .map(|(name, target)| {
                let path = folder.join(name);
                ExportRequest {
                    actor: Actor::User,
                    target: *target,
                    format,
                    // What turns up only after the question is not replaced.
                    overwrite: path.symlink_metadata().is_ok(),
                    path,
                    despite_problems,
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
                let exported = session.export_all(&requests)?;
                return Ok(Some(ExportedAll { folder, exported }));
            }
            Existing::PickAgain => {}
            Existing::Keep => return Ok(None),
        }
    }
}

/// What the file or folder of each part and each board is called. Those that would have the same name get a number. It
/// counts all parts or all boards of the project, so that each keeps its name whichever others are exported (A556,
/// A589).
pub fn export_names(project: &Project, format: ExportFormat) -> BTreeMap<ExportItem, String> {
    let parts = project.parts.iter().map(|part| (ExportItem::Part(part.id), &*part.name));
    let boards = project.boards.iter().map(|board| (ExportItem::Board(board.id), &*board.name));
    let stems = told_apart(parts.collect()).chain(told_apart(boards.collect()));
    stems.map(|(item, stem)| (item, dialogs::export_name(&stem, format))).collect()
}

/// Names are compared in capitals, as Windows does. In small letters "ΜΕΡΟΣ" and "μεροσ" differ, and one of the two files
/// would replace the other.
fn told_apart(names: Vec<(ExportItem, &str)>) -> impl Iterator<Item = (ExportItem, String)> {
    let stems: Vec<_> = names.into_iter().map(|(item, name)| (item, dialogs::file_stem(name))).collect();
    let mut taken: HashSet<String> = stems.iter().map(|(_, stem)| stem.to_uppercase()).collect();
    let mut given = HashSet::new();
    stems.into_iter().map(move |(item, stem)| {
        let is_first = given.insert(stem.to_uppercase());
        let mut numbered = (2_u32..).map(|number| format!("{stem} ({number})"));
        let free = if is_first { None } else { numbered.find(|name| taken.insert(name.to_uppercase())) };
        (item, free.unwrap_or(stem))
    })
}

/// Returns the folder with what was written, or nothing when cancelled. Boards with errors are refused before the user
/// has to pick a folder, unless they want the files `despite_problems`.
#[tauri::command]
pub async fn exchange_export_all<R: Runtime>(
    app: AppHandle<R>,
    desktop: State<'_, Arc<Desktop>>,
    items: Vec<ExportItem>,
    format: ExportFormat,
    despite_problems: bool,
) -> Result<Option<ExportedAll>, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || {
        let pick = || dialogs::pick_folder_for_all(&app, format);
        let ask = |names: &[&str]| dialogs::ask_to_replace(&app, names, format);
        export_all_as_user(&session, &items, format, despite_problems, pick, ask)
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
        session.view().check_export(target, format, despite_problems)?;
        match dialogs::pick_export(&app, &name, format)? {
            Some(path) => export_as_user(&session, target, format, path, despite_problems).map(Some),
            None => Ok(None),
        }
    })
    .await
}

/// Writes a flat shape for a laser cutter into the file that `pick` returns for this name. Returns nothing when there is
/// none.
pub fn cut_as_user(
    session: &Session,
    shape: FlatShape,
    pick: impl FnOnce(&str) -> Result<Option<PathBuf>, SessionError>,
) -> Result<Option<CuttingFile>, SessionError> {
    // The user does not pick a file in vain.
    session.view().check_cutting(&shape)?;
    let name = name_of_shape(&session.snapshot().project, &shape).ok_or_else(no_longer_there)?;
    let Some(path) = pick(&name)? else { return Ok(None) };
    session.write_cutting(&CuttingRequest { actor: Actor::User, shape, path, overwrite: true }).map(Some)
}

fn name_of_shape(project: &Project, shape: &FlatShape) -> Option<String> {
    match shape {
        FlatShape::Face { part, .. } => Some(project.part(*part)?.name.clone()),
        FlatShape::Sketch { part, sketch } => {
            let part = project.part(*part)?;
            let step = part.features.iter().find(|step| step.id == *sketch)?;
            Some(format!("{} {}", part.name, step.name))
        }
    }
}

#[tauri::command]
pub async fn exchange_export_cutting<R: Runtime>(
    app: AppHandle<R>,
    desktop: State<'_, Arc<Desktop>>,
    shape: FlatShape,
) -> Result<Option<CuttingFile>, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || {
        cut_as_user(&session, shape, |name| dialogs::pick_export(&app, name, ExportFormat::Cutting))
    })
    .await
}

/// The same for parts that a 3D printer makes, all of them in one file.
pub fn print_as_user(
    session: &Session,
    parts: Vec<PartId>,
    pick: impl FnOnce(&str) -> Result<Option<PathBuf>, SessionError>,
) -> Result<Option<PrintingFile>, SessionError> {
    session.view().check_printing(&parts)?;
    let snapshot = session.snapshot();
    let project = &snapshot.project;
    let name = match &parts[..] {
        [only] => &project.part(*only).ok_or_else(no_longer_there)?.name,
        _ => &project.name,
    };
    let Some(path) = pick(name)? else { return Ok(None) };
    session.write_printing(&PrintingRequest { actor: Actor::User, parts, path, overwrite: true }).map(Some)
}

#[tauri::command]
pub async fn exchange_export_printing<R: Runtime>(
    app: AppHandle<R>,
    desktop: State<'_, Arc<Desktop>>,
    parts: Vec<PartId>,
) -> Result<Option<PrintingFile>, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || {
        print_as_user(&session, parts, |name| dialogs::pick_export(&app, name, ExportFormat::ThreeMf))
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
    background::run(move || match dialogs::pick_step_file(&app, "Import a STEP file")? {
        Some(path) => session.import_step(Actor::User, None, &path, part).map(Some),
        None => Ok(None),
    })
    .await
}

/// Puts the STEP file that `pick` returns on a footprint of the project. Returns nothing when there is none.
pub fn add_shape_as_user(
    session: &Session,
    footprint: FootprintId,
    pick: impl FnOnce() -> Result<Option<PathBuf>, SessionError>,
) -> Result<Option<PlacedShape>, SessionError> {
    let Some(path) = pick()? else { return Ok(None) };
    // The window does not ask where a file comes from.
    let (source, license) = (String::new(), String::new());
    let request = ShapeRequest { actor: Actor::User, base_revision: None, footprint, path, source, license };
    session.add_shape(request).map(Some)
}

/// Gives a footprint of the project the 3D shape of a file. Returns nothing when cancelled.
#[tauri::command]
pub async fn exchange_add_shape<R: Runtime>(
    app: AppHandle<R>,
    desktop: State<'_, Arc<Desktop>>,
    footprint: FootprintId,
) -> Result<Option<PlacedShape>, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || {
        add_shape_as_user(&session, footprint, || dialogs::pick_step_file(&app, "Choose a STEP file with the 3D shape"))
    })
    .await
}

/// Turns a 3D shape by a quarter about an axis of its footprint, or moves it to the next place.
#[tauri::command]
pub async fn exchange_turn_shape(
    desktop: State<'_, Arc<Desktop>>,
    footprint: FootprintId,
    index: usize,
    about: Option<Axis>,
) -> Result<PlacedShape, SessionError> {
    let session = desktop.projects.session()?;
    let request = ShapeTurn { actor: Actor::User, base_revision: None, footprint, index, about };
    background::run(move || session.turn_shape(request)).await
}

/// Lets KiCad's 3D shape of `like` stand in for that of a footprint. Without it, each footprint gets the shape of one
/// that differs only in the pad below or its vias, if there is one.
#[tauri::command]
pub async fn exchange_use_similar(
    desktop: State<'_, Arc<Desktop>>,
    footprints: Vec<FootprintId>,
    like: Option<LibraryRef>,
) -> Result<ChangeOutcome, SessionError> {
    let session = desktop.projects.session()?;
    let request = SimilarRequest { actor: Actor::User, base_revision: None, footprints, like };
    background::run(move || session.use_similar(request)).await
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
