//! Sends the web view only the bodies it does not have yet.
//!
//! The web view keeps a hash for every body it draws and sends them along with its question. The answer lists every body
//! of the scene with its hash, followed by the bodies whose hash was missing or different, in the `mesh-data` scene
//! format. A hash begins with the key of the body's shape, so that a shape is not sent either while a body has it.

use std::{
    collections::{HashMap, HashSet},
    hash::{DefaultHasher, Hasher},
    sync::Arc,
};

use allsmith_doc_model::{AssemblyId, BoardId, PartId, Point3};
use allsmith_mesh_data::{SceneBody, ShapeKey, encode_scene};
use allsmith_session::{ErrorCode, Session, SessionError};
use serde::{Deserialize, Serialize};
use tauri::{State, ipc::Response};
use ts_rs::TS;

use crate::{background, state::Desktop};

/// What the 3D view can show. `ModelRef` is only what also has drawings and exports, so it knows no board by itself.
#[derive(Debug, Clone, Copy, Deserialize, TS)]
#[serde(tag = "type", content = "id", rename_all = "snake_case")]
#[ts(export, export_to = "desktop/")]
pub enum ShownModel {
    Part(PartId),
    Assembly(AssemblyId),
    Board(BoardId),
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "desktop/")]
pub struct SceneHeader {
    #[ts(type = "number")]
    pub revision: u64,
    /// Every body of the scene. Anything else the web view still holds is gone.
    pub bodies: Vec<SceneEntry>,
    /// Of an assembly, when they are asked for.
    pub ways: Vec<SceneWay>,
    /// Why a board by itself has no body, if it has none.
    pub without_body: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "desktop/")]
pub struct SceneEntry {
    pub id: String,
    /// Compared for equality only, and only while the app runs.
    pub hash: String,
}

/// Where all bodies go whose ids begin like this, until the assembly is fully apart.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "desktop/")]
pub struct SceneWay {
    pub beginning: String,
    /// In millimetres.
    pub way: Point3,
}

pub struct SceneUpdate {
    pub header: SceneHeader,
    pub changed: Vec<SceneBody>,
    /// The shapes of the bodies that the web view has.
    pub known_shapes: HashSet<ShapeKey>,
}

pub fn scene_update(
    session: &Session,
    model: ShownModel,
    known: &HashMap<String, String>,
    exploded: bool,
) -> Result<SceneUpdate, SessionError> {
    let view = session.view();
    let mut without_body = None;
    let scene = match model {
        ShownModel::Part(part) => view.part_scene(part)?,
        ShownModel::Assembly(assembly) => view.assembly_scene(assembly)?,
        ShownModel::Board(board) => view.board_scene(board)?.unwrap_or_else(|reason| {
            without_body = Some(reason);
            Vec::new()
        }),
    };
    let mut update = changed_since(view.revision(), scene, known);
    update.header.without_body = without_body;
    if let ShownModel::Assembly(assembly) = model
        && exploded
    {
        let ways = view.ways_apart(assembly)?;
        let ways = ways.iter().map(|(instance, way)| SceneWay { beginning: format!("{instance}/"), way: *way });
        update.header.ways = ways.collect();
    }
    Ok(update)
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
    let known_shapes = known.values().filter_map(|hash| hash.split_once(BETWEEN)?.0.parse().ok()).collect();
    let header = SceneHeader { revision, bodies, ways: Vec::new(), without_body: None };
    SceneUpdate { header, changed, known_shapes }
}

/// Between the key of the shape and the hash of place and colour.
const BETWEEN: char = ':';

fn content_hash(body: &SceneBody) -> String {
    let mut hasher = DefaultHasher::new();
    let numbers = body.transform.iter().chain(&body.color);
    numbers.for_each(|number| hasher.write_u32(number.to_bits()));
    format!("{}{BETWEEN}{:016x}", body.shape.key(), hasher.finish())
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
        out.extend(encode_scene(&self.changed, &self.known_shapes));
        Ok(out)
    }
}

#[tauri::command]
pub async fn scene_changes(
    desktop: State<'_, Arc<Desktop>>,
    model: ShownModel,
    known: HashMap<String, String>,
    exploded: bool,
) -> Result<Response, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || scene_update(&session, model, &known, exploded)?.encode().map(Response::new)).await
}
