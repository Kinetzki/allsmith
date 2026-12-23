//! Sends the web view only the bodies it does not have yet.
//!
//! The web view keeps a hash for every body it draws and sends them along with its question.
//! The answer lists every body of the scene with its hash, followed by the bodies whose hash
//! was missing or different, in the `mesh-data` scene format.

use std::{
    collections::HashMap,
    hash::{DefaultHasher, Hasher},
    sync::Arc,
};

use allsmith_doc_model::ModelRef;
use allsmith_mesh_data::{SceneBody, encode_scene};
use allsmith_session::{ErrorCode, Session, SessionError};
use serde::Serialize;
use tauri::{State, ipc::Response};
use ts_rs::TS;

use crate::{background, queries::at_one_revision, state::Desktop};

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "desktop/")]
pub struct SceneHeader {
    #[ts(type = "number")]
    pub revision: u64,
    /// Every body of the scene. Anything else the web view still holds is gone.
    pub bodies: Vec<SceneEntry>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "desktop/")]
pub struct SceneEntry {
    pub id: String,
    /// Compared for equality only, and only while the app runs.
    pub hash: String,
}

pub struct SceneUpdate {
    pub header: SceneHeader,
    pub changed: Vec<SceneBody>,
}

pub fn scene_update(
    session: &Session,
    model: ModelRef,
    known: &HashMap<String, String>,
) -> Result<SceneUpdate, SessionError> {
    let (revision, scene) = at_one_revision(session, || match model {
        ModelRef::Part(part) => session.part_scene(part),
        ModelRef::Assembly(assembly) => session.assembly_scene(assembly),
    })?;
    Ok(changed_since(revision, scene, known))
}

pub fn changed_since(revision: u64, scene: Vec<SceneBody>, known: &HashMap<String, String>) -> SceneUpdate {
    let mut bodies = Vec::with_capacity(scene.len());
    let mut changed = Vec::new();
    for body in scene {
        let hash = content_hash(&body);
        let is_known = known.get(&body.id) == Some(&hash);
        bodies.push(SceneEntry { id: body.id.clone(), hash });
        if !is_known {
            changed.push(body);
        }
    }
    SceneUpdate { header: SceneHeader { revision, bodies }, changed }
}

fn content_hash(body: &SceneBody) -> String {
    let mut hasher = DefaultHasher::new();
    hasher.write(&encode_scene(std::slice::from_ref(body)));
    format!("{:016x}", hasher.finish())
}

impl SceneUpdate {
    /// The header's length as a little-endian `u32`, the header as JSON, then the scene.
    pub fn encode(&self) -> Result<Vec<u8>, SessionError> {
        let header = serde_json::to_vec(&self.header).map_err(|cause| {
            tracing::error!(%cause, "the scene header could not be encoded");
            SessionError::new(ErrorCode::Internal, "the model could not be prepared for display")
        })?;
        let mut out = (header.len() as u32).to_le_bytes().to_vec();
        out.extend(header);
        out.extend(encode_scene(&self.changed));
        Ok(out)
    }
}

#[tauri::command]
pub async fn scene_changes(
    desktop: State<'_, Arc<Desktop>>,
    model: ModelRef,
    known: HashMap<String, String>,
) -> Result<Response, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || scene_update(&session, model, &known)?.encode().map(Response::new)).await
}
