//! The automatic router in the window. Its progress arrives as events.

use std::{collections::BTreeSet, sync::Arc};

use allsmith_doc_model::BoardId;
use allsmith_electronics_model::NetName;
use allsmith_routing_jobs::{RouteRequest, RoutingReport};
use allsmith_session::{Actor, SessionError};
use tauri::State;

use crate::{background, state::Desktop};

/// Returns as soon as the router works. Without `nets` it takes all that have open connections.
#[tauri::command]
pub async fn routing_start(
    desktop: State<'_, Arc<Desktop>>,
    board: BoardId,
    nets: Option<BTreeSet<NetName>>,
) -> Result<RoutingReport, SessionError> {
    let project = desktop.projects.opened()?;
    let request = RouteRequest { actor: Actor::User, base_revision: None, board, nets };
    background::run(move || project.jobs.start(request)).await
}

/// Stops the router, whoever started it, and answers when its last finished round is on the board.
#[tauri::command]
pub async fn routing_stop(desktop: State<'_, Arc<Desktop>>) -> Result<Option<RoutingReport>, SessionError> {
    let project = desktop.projects.opened()?;
    background::run(move || {
        project.jobs.finish();
        Ok(project.jobs.report())
    })
    .await
}

/// How the latest job stands, for a window that has missed the events.
#[tauri::command]
pub async fn routing_report(desktop: State<'_, Arc<Desktop>>) -> Result<Option<RoutingReport>, SessionError> {
    let project = desktop.projects.opened()?;
    background::run(move || Ok(project.jobs.report())).await
}
