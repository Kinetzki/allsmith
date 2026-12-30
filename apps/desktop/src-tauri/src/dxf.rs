//! Drawings of other programs that the user picks for a sketch.

use std::{path::PathBuf, sync::Arc};

use allsmith_doc_model::{FeatureId, PartId};
use allsmith_session::{Actor, DxfDrawing, DxfInsertion, FlatFileUnit, InsertDxfRequest, InsertedDxf, SessionError};
use serde::Serialize;
use tauri::{AppHandle, Runtime, State};
use ts_rs::TS;

use crate::{background, dialogs, project::OpenProject, state::Desktop};

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "desktop/")]
pub struct PickedDxf {
    /// To be named when the file is read in another unit or inserted.
    pub path: PathBuf,
    pub drawing: DxfDrawing,
}

/// Asks for a file and shows what is in it. Returns nothing when cancelled.
#[tauri::command]
pub async fn dxf_pick<R: Runtime>(
    app: AppHandle<R>,
    desktop: State<'_, Arc<Desktop>>,
) -> Result<Option<PickedDxf>, SessionError> {
    let project = desktop.projects.opened()?;
    background::run(move || read_picked(&project, || dialogs::pick_dxf_file(&app))).await
}

/// From now on the web view can name the file, if it can be read.
pub fn read_picked(
    project: &OpenProject,
    pick: impl FnOnce() -> Result<Option<PathBuf>, SessionError>,
) -> Result<Option<PickedDxf>, SessionError> {
    let Some(path) = pick()? else { return Ok(None) };
    let drawing = project.session.read_dxf(&path, None)?;
    project.picked.add(path.clone());
    Ok(Some(PickedDxf { path, drawing }))
}

/// What the file is when a length of 1 in it means this.
#[tauri::command]
pub async fn dxf_read(
    desktop: State<'_, Arc<Desktop>>,
    path: PathBuf,
    unit: FlatFileUnit,
) -> Result<DxfDrawing, SessionError> {
    let project = desktop.projects.opened()?;
    project.picked.check(&path)?;
    background::run(move || project.session.read_dxf(&path, Some(unit))).await
}

#[tauri::command]
pub async fn dxf_insert(
    desktop: State<'_, Arc<Desktop>>,
    part: PartId,
    sketch: FeatureId,
    insertion: DxfInsertion,
) -> Result<InsertedDxf, SessionError> {
    let project = desktop.projects.opened()?;
    project.picked.check(&insertion.path)?;
    let request = InsertDxfRequest { actor: Actor::User, base_revision: None, part, sketch, insertion };
    background::run(move || project.session.insert_dxf(request)).await
}
