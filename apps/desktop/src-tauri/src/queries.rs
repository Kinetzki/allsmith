//! Read-only questions about the open project.

use std::sync::Arc;

use allsmith_doc_model::{AssemblyId, BoardId, Member};
use allsmith_electronics_model::NetName;
use allsmith_kernel_proto::Topology;
use allsmith_session::{
    BomRow, BoxedComponent, CheckedItem, InterferenceReport, Lifted, ProblemCounts, Problems, SceneRequest, Session,
    SessionError, TrackPreview, TrackRequest,
};
use serde::Serialize;
use tauri::State;
use ts_rs::TS;

use crate::{background, state::Desktop};

const CONSISTENT_READ_ATTEMPTS: u32 = 5;

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export, export_to = "desktop/")]
pub struct ShownTopology {
    #[ts(type = "number")]
    pub revision: u64,
    pub topology: Arc<Topology>,
}

/// Pairs an answer with the revision it belongs to, reading again when a change slips in
/// between. If changes never pause, the older revision is reported and the next change event
/// makes the window ask again.
pub fn at_one_revision<T>(
    session: &Session,
    read: impl Fn() -> Result<T, SessionError>,
) -> Result<(u64, T), SessionError> {
    let mut attempt = 1;
    loop {
        let revision = session.snapshot().revision;
        let answer = read()?;
        if session.snapshot().revision == revision || attempt == CONSISTENT_READ_ATTEMPTS {
            return Ok((revision, answer));
        }
        attempt += 1;
    }
}

#[tauri::command]
pub async fn query_topology(desktop: State<'_, Arc<Desktop>>, of: Member) -> Result<ShownTopology, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || {
        let (revision, topology) = at_one_revision(&session, || session.topology(of))?;
        Ok(ShownTopology { revision, topology })
    })
    .await
}

#[tauri::command]
pub async fn query_interference(
    desktop: State<'_, Arc<Desktop>>,
    assembly: AssemblyId,
) -> Result<InterferenceReport, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || session.interference(assembly)).await
}

/// The components on the boards of an assembly that a box stands in for, and why.
#[tauri::command]
pub async fn query_boxed_components(
    desktop: State<'_, Arc<Desktop>>,
    assembly: AssemblyId,
) -> Result<Vec<BoxedComponent>, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || session.boxed_components(assembly)).await
}

#[tauri::command]
pub async fn query_bill_of_materials(
    desktop: State<'_, Arc<Desktop>>,
    assembly: AssemblyId,
) -> Result<Vec<BomRow>, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || session.bill_of_materials(assembly)).await
}

/// The nets of what a scene shows under these names, in their order. Null for what belongs to none.
#[tauri::command]
pub async fn query_nets(
    desktop: State<'_, Arc<Desktop>>,
    request: SceneRequest,
    items: Vec<String>,
) -> Result<Vec<Option<NetName>>, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || items.iter().map(|item| session.net_of(&request, item)).collect()).await
}

/// What the window needs to know of things on a board that the user begins to move.
#[tauri::command]
pub async fn query_lifted(
    desktop: State<'_, Arc<Desktop>>,
    board: BoardId,
    items: Vec<String>,
) -> Result<Lifted, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || session.lift(board, &items)).await
}

/// What a click would lay. Changes nothing.
#[tauri::command]
pub async fn query_track(
    desktop: State<'_, Arc<Desktop>>,
    board: BoardId,
    request: TrackRequest,
) -> Result<TrackPreview, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || session.preview_track(board, &request)).await
}

/// What the checks have found, as far as it is known by now.
#[tauri::command]
pub async fn query_problems(desktop: State<'_, Arc<Desktop>>, item: CheckedItem) -> Result<Problems, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || session.problems(item)).await
}

/// How much is wrong with every circuit and board, as far as it is known by now.
#[tauri::command]
pub async fn query_problem_counts(desktop: State<'_, Arc<Desktop>>) -> Result<Vec<ProblemCounts>, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || Ok(session.problem_counts())).await
}
