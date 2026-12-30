use std::sync::Arc;

use allsmith_flat_scene::Piece;

use super::{Names, ShownPiece, parts::extract};

/// Items that stay as they are while the rest of the scene is dimmed.
#[derive(Default)]
pub(crate) struct Lit {
    names: Names,
    /// What they consist of, in the order of the scene.
    pieces: Vec<Arc<Piece>>,
}

impl Lit {
    /// Items that are lifted out of the scene are remembered. They lie above it already.
    pub fn set(&mut self, names: Names, scene: &[Arc<ShownPiece>], lifted: &Names) {
        if self.names != names {
            self.names = names;
            self.update(scene, lifted);
        }
    }

    /// Follows the items into another scene, or takes others of them after some were lifted or put back.
    pub fn update(&mut self, scene: &[Arc<ShownPiece>], lifted: &Names) {
        let names = self.names.without(lifted);
        let lit = |shown: &Arc<ShownPiece>| {
            let is_meant = names.find_in(&shown.piece)?;
            Some(Arc::new(extract(&shown.piece, |item| is_meant.get(item as usize) == Some(&true))))
        };
        self.pieces = scene.iter().filter_map(lit).collect();
    }

    /// Nothing when no item is lit, and then nothing is dimmed.
    pub fn pieces(&self) -> Option<Vec<&Arc<Piece>>> {
        (!self.names.is_empty()).then(|| self.pieces.iter().collect())
    }
}
