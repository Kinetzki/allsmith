use std::sync::Arc;

use allsmith_flat_scene::Piece;

use super::{Names, Pose, ShownPiece, parts::Parts};

/// What lies above the scene and follows the pointer: a scene of its own, or items of the one below, lifted out of it
/// or copied.
#[derive(Default)]
pub(crate) struct Preview {
    pub pose: Pose,
    own: Vec<Arc<ShownPiece>>,
    /// Missing in the scene below.
    pub lifted: Names,
    /// Still in the scene below, too.
    copied: Names,
    /// The pieces below that have some of these items, in the order of the scene.
    parts: Vec<Parts>,
}

impl Preview {
    pub fn of_pieces(own: Vec<Arc<ShownPiece>>) -> Self {
        Self { own, ..Self::default() }
    }

    pub fn lifting(lifted: Names, scene: &[Arc<ShownPiece>]) -> Self {
        Self { lifted, ..Self::default() }.above(scene)
    }

    pub fn copying(copied: Names, scene: &[Arc<ShownPiece>]) -> Self {
        Self { copied, ..Self::default() }.above(scene)
    }

    fn above(mut self, scene: &[Arc<ShownPiece>]) -> Self {
        self.update(scene);
        self
    }

    /// Takes the items out of another scene. The parts of pieces that stay are the same as before, so that nothing has
    /// to be uploaded again.
    pub fn update(&mut self, scene: &[Arc<ShownPiece>]) {
        let items = if self.lifted.is_empty() { &self.copied } else { &self.lifted };
        let split = |shown: &Arc<ShownPiece>| {
            let known = self.parts.iter().find(|parts| Arc::ptr_eq(&parts.whole, &shown.piece));
            known.cloned().or_else(|| Parts::of(&shown.piece, items))
        };
        self.parts = scene.iter().filter_map(split).collect();
    }

    /// In the order they are drawn.
    pub fn pieces(&self) -> impl Iterator<Item = &Arc<Piece>> {
        self.own.iter().map(|shown| &shown.piece).chain(self.parts.iter().map(|parts| &parts.lifted))
    }

    /// The scene without what was lifted out of it.
    pub fn rest_of<'a>(&'a self, scene: &'a [Arc<ShownPiece>]) -> impl Iterator<Item = &'a Arc<Piece>> {
        let lifted = if self.lifted.is_empty() { &[][..] } else { &self.parts };
        let mut parts = lifted.iter().peekable();
        scene.iter().map(move |shown| {
            let own_parts = parts.next_if(|parts| Arc::ptr_eq(&parts.whole, &shown.piece));
            own_parts.map_or(&shown.piece, |parts| &parts.rest)
        })
    }
}
