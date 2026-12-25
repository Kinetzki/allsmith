use std::{collections::BTreeMap, sync::Arc};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{Color, FlatScene, Mark, Piece, View};

/// What a viewer needs to show another scene than the one it has.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneUpdate {
    pub background: Color,
    pub view: View,
    /// All pieces of the scene in the order they are drawn, also those that the viewer already has.
    pub order: Vec<(String, Mark)>,
    /// Those that it lacks.
    pub pieces: Vec<Arc<Piece>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("the drawing cannot be read: {0}")]
pub struct UnreadableScene(pub(crate) String);

impl FlatScene {
    /// `known` holds the marks of the pieces that the viewer has, by name.
    pub fn update_for(&self, known: &BTreeMap<String, Mark>) -> SceneUpdate {
        let is_new = |piece: &&Arc<Piece>| known.get(&piece.name) != Some(&piece.mark);
        SceneUpdate {
            background: self.background,
            view: self.view,
            order: self.pieces.iter().map(|piece| (piece.name.clone(), piece.mark)).collect(),
            pieces: self.pieces.iter().filter(is_new).cloned().collect(),
        }
    }
}

impl From<FlatScene> for SceneUpdate {
    fn from(scene: FlatScene) -> Self {
        scene.update_for(&BTreeMap::new())
    }
}

impl SceneUpdate {
    pub fn encode(&self) -> Result<Vec<u8>, UnreadableScene> {
        rmp_serde::to_vec_named(self).map_err(|error| UnreadableScene(error.to_string()))
    }

    /// Only the form is checked. Whoever draws the pieces has to check that their numbers make sense.
    pub fn decode(bytes: &[u8]) -> Result<Self, UnreadableScene> {
        rmp_serde::from_slice(bytes).map_err(|error| UnreadableScene(error.to_string()))
    }
}
