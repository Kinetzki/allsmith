use std::sync::Arc;

use allsmith_flat_scene::Piece;

use super::{Names, Pose, ShownPiece, parts::Parts};

/// What lies above the scene and follows the pointer: a scene of its own, or items that were lifted out of the one
/// below.
#[derive(Default)]
pub(crate) struct Preview {
    pub pose: Pose,
    own: Vec<Arc<ShownPiece>>,
    pub lifted: Names,
    /// The pieces below that have some of these items, in the order of the scene.
    parts: Vec<Parts>,
}

impl Preview {
    pub fn of_pieces(own: Vec<Arc<ShownPiece>>) -> Self {
        Self { own, ..Self::default() }
    }

    pub fn of_items(lifted: Names, scene: &[Arc<ShownPiece>]) -> Self {
        let mut preview = Self { lifted, ..Self::default() };
        preview.update(scene);
        preview
    }

    /// Lifts the items out of another scene. The parts of pieces that stay are the same as before, so that nothing has
    /// to be uploaded again.
    pub fn update(&mut self, scene: &[Arc<ShownPiece>]) {
        let split = |shown: &Arc<ShownPiece>| {
            let known = self.parts.iter().find(|parts| Arc::ptr_eq(&parts.whole, &shown.piece));
            known.cloned().or_else(|| Parts::of(&shown.piece, &self.lifted))
        };
        self.parts = scene.iter().filter_map(split).collect();
    }

    /// In the order they are drawn.
    pub fn pieces(&self) -> impl Iterator<Item = &Arc<Piece>> {
        self.own.iter().map(|shown| &shown.piece).chain(self.parts.iter().map(|parts| &parts.lifted))
    }

    /// The scene without what was lifted out of it.
    pub fn rest_of<'a>(&'a self, scene: &'a [Arc<ShownPiece>]) -> impl Iterator<Item = &'a Arc<Piece>> {
        let mut parts = self.parts.iter().peekable();
        scene.iter().map(move |shown| {
            let own_parts = parts.next_if(|parts| Arc::ptr_eq(&parts.whole, &shown.piece));
            own_parts.map_or(&shown.piece, |parts| &parts.rest)
        })
    }
}
