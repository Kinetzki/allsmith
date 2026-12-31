//! Looks for parts in the library.

use std::sync::Arc;

use allsmith_electronics_model::{Footprint, LibraryRef, Symbol, Turn};
use allsmith_part_library::{OwnState, PartKind, Query, SearchPage};
use allsmith_session::{Actor, AddedParts, PartPicture, PartSource, ProjectPart, SessionError, ShapeInSight};
use serde::Serialize;
use tauri::{State, ipc::Response};
use ts_rs::TS;

use crate::{background, flat_scenes, state::Desktop};

#[derive(Debug, Clone, Serialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export, export_to = "desktop/")]
pub enum LibraryItem {
    Symbol { symbol: Box<Symbol> },
    Footprint { footprint: Box<Footprint> },
}

#[tauri::command]
pub async fn library_search(desktop: State<'_, Arc<Desktop>>, query: Query) -> Result<SearchPage, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || Ok(session.view().electronic_parts().search(&query)?)).await
}

#[tauri::command]
pub async fn library_item(
    desktop: State<'_, Arc<Desktop>>,
    kind: PartKind,
    name: LibraryRef,
) -> Result<LibraryItem, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || {
        let parts = session.view().electronic_parts();
        Ok(match kind {
            PartKind::Symbol => LibraryItem::Symbol { symbol: Box::new(parts.symbol(&name)?) },
            PartKind::Footprint => LibraryItem::Footprint { footprint: Box::new(parts.footprint(&name)?) },
        })
    })
    .await
}

/// Where the user's own library is, and which of its files are of no use.
#[tauri::command]
pub async fn library_own(desktop: State<'_, Arc<Desktop>>) -> Result<OwnState, SessionError> {
    let library = Arc::clone(&desktop.library);
    background::run(move || Ok(library.own())).await
}

/// What components with this footprint would look like in 3D.
#[tauri::command]
pub async fn library_shape(desktop: State<'_, Arc<Desktop>>, name: LibraryRef) -> Result<ShapeInSight, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || session.view().shape_in_sight(&name)).await
}

/// A flat scene. `unit`, `turn` and `mirrored` say how a symbol is to stand and mean nothing for a footprint.
#[tauri::command]
pub async fn library_scene(
    desktop: State<'_, Arc<Desktop>>,
    kind: PartKind,
    name: LibraryRef,
    unit: u16,
    turn: Turn,
    mirrored: bool,
) -> Result<Response, SessionError> {
    let session = desktop.projects.session()?;
    let picture = match kind {
        PartKind::Symbol => PartPicture::Symbol { unit, turn, mirrored },
        PartKind::Footprint => PartPicture::Footprint,
    };
    background::run(move || flat_scenes::whole(&session.view().library_scene(&name, picture)?).map(Response::new)).await
}

/// The same for a part as the project has it. `unit` counts from 1 and means nothing for a footprint.
#[tauri::command]
pub async fn library_part_scene(
    desktop: State<'_, Arc<Desktop>>,
    part: ProjectPart,
    unit: u16,
) -> Result<Response, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || flat_scenes::whole(&session.view().project_part_scene(part, unit)?).map(Response::new))
        .await
}

/// Copies a part of the project into the user's own library, together with what belongs to it.
#[tauri::command]
pub async fn library_add(
    desktop: State<'_, Arc<Desktop>>,
    part: ProjectPart,
    replace: bool,
) -> Result<AddedParts, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || session.add_to_library(Actor::User, part, replace)).await
}
