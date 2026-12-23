//! Read-only questions about the open project.

use std::sync::Arc;

use allsmith_doc_model::{AssemblyId, PartId};
use allsmith_kernel_proto::Topology;
use allsmith_session::{BomRow, Interference, Session, SessionError, Snapshot};
use serde::Serialize;
use tauri::State;
use ts_rs::TS;

use crate::{background, state::Desktop};

const CONSISTENT_READ_ATTEMPTS: u32 = 5;

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export, export_to = "desktop/")]
pub struct PartTopology {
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
pub async fn query_snapshot(desktop: State<'_, Arc<Desktop>>) -> Result<Arc<Snapshot>, SessionError> {
    Ok(desktop.projects.session()?.snapshot())
}

#[tauri::command]
pub async fn query_topology(desktop: State<'_, Arc<Desktop>>, part: PartId) -> Result<PartTopology, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || {
        let (revision, topology) = at_one_revision(&session, || session.topology(part))?;
        Ok(PartTopology { revision, topology })
    })
    .await
}

#[tauri::command]
pub async fn query_interference(
    desktop: State<'_, Arc<Desktop>>,
    assembly: AssemblyId,
) -> Result<Vec<Interference>, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || session.interference(assembly)).await
}

#[tauri::command]
pub async fn query_bill_of_materials(
    desktop: State<'_, Arc<Desktop>>,
    assembly: AssemblyId,
) -> Result<Vec<BomRow>, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || session.bill_of_materials(assembly)).await
}
