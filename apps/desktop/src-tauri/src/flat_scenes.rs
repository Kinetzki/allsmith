//! Pages and boards for the web view, as the pieces that it does not have yet.

use std::{collections::BTreeMap, sync::Arc};

use allsmith_flat_scene::{FlatScene, Mark};
use allsmith_session::{ErrorCode, SceneRequest, SessionError};
use tauri::{State, ipc::Response};

use crate::{background, state::Desktop};

/// As an update for somebody who has nothing of it.
pub fn whole(scene: &FlatScene) -> Result<Vec<u8>, SessionError> {
    encoded(scene, &BTreeMap::new())
}

fn encoded(scene: &FlatScene, known: &BTreeMap<String, Mark>) -> Result<Vec<u8>, SessionError> {
    scene.update_for(known).encode().map_err(|cause| {
        tracing::error!(%cause, "a scene could not be encoded");
        SessionError::new(ErrorCode::Internal, "this could not be prepared for display")
    })
}

/// `known` holds the mark of every piece the web view has, by name. The answer is a `flat-scene` update. A change that
/// comes in between is announced by an event of its own, and the web view then asks again.
#[tauri::command]
pub async fn flat_scene_changes(
    desktop: State<'_, Arc<Desktop>>,
    request: SceneRequest,
    known: BTreeMap<String, Mark>,
) -> Result<Response, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || encoded(&session.view().scene(&request)?, &known).map(Response::new)).await
}
