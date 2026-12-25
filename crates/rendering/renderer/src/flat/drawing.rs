use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, OnceLock},
};

use allsmith_flat_scene::{Color, Piece, SceneUpdate, View};

use super::{
    check::{check_piece, check_view},
    index::PieceIndex,
};
use crate::{RenderError, theme::PAPER};

/// The scene on screen. Kept in memory for picking and to refill a recreated device.
pub(crate) struct Drawing {
    pub background: Color,
    /// Absent until there is a scene.
    pub view: Option<View>,
    /// In the order they are drawn.
    pub pieces: Vec<Arc<ShownPiece>>,
}

/// A checked piece.
pub(crate) struct ShownPiece {
    pub piece: Arc<Piece>,
    index: OnceLock<PieceIndex>,
}

impl Default for Drawing {
    fn default() -> Self {
        Self { background: PAPER, view: None, pieces: Vec::new() }
    }
}

impl Drawing {
    /// Takes over the new scene as a whole, or nothing of it.
    pub fn update(&mut self, update: &SceneUpdate) -> Result<(), RenderError> {
        let pieces = check_view(&update.view).and_then(|()| pieces_after(&self.pieces, update));
        self.pieces = pieces.map_err(RenderError::BadScene)?;
        self.background = update.background;
        self.view = Some(update.view);
        Ok(())
    }

    /// Keeps the background, so that the next scene appears without a flash.
    pub fn clear(&mut self) {
        self.view = None;
        self.pieces.clear();
    }
}

/// The pieces of a new scene. Those that stay are the same as before, so that nothing has to be worked out or uploaded
/// again. Problems are given in words.
pub(super) fn pieces_after(before: &[Arc<ShownPiece>], update: &SceneUpdate) -> Result<Vec<Arc<ShownPiece>>, String> {
    let known: BTreeMap<&str, _> = before.iter().map(|shown| (shown.piece.name.as_str(), shown)).collect();
    let mut sent = BTreeMap::new();
    for piece in &update.pieces {
        check_piece(piece)?;
        if sent.insert(piece.name.as_str(), piece).is_some() {
            return Err(format!("piece {:?} was sent twice", piece.name));
        }
    }
    let mut listed = BTreeSet::new();
    let mut pieces = Vec::with_capacity(update.order.len());
    for (name, mark) in &update.order {
        if !listed.insert(name) {
            return Err(format!("piece {name:?} is listed twice"));
        }
        let has_mark = |piece: &Piece| piece.mark == *mark;
        let kept = known.get(name.as_str()).filter(|shown| has_mark(&shown.piece));
        pieces.push(match (kept, sent.remove(name.as_str())) {
            (Some(shown), piece) if piece.is_none_or(|piece| has_mark(piece)) => Arc::clone(shown),
            (None, Some(piece)) if has_mark(piece) => {
                Arc::new(ShownPiece { piece: Arc::clone(piece), index: OnceLock::new() })
            }
            _ => return Err(format!("piece {name:?} is missing or has another mark")),
        });
    }
    if let Some(name) = sent.keys().next() {
        return Err(format!("piece {name:?} was sent, but is not listed"));
    }
    Ok(pieces)
}

impl ShownPiece {
    /// Built on first use, because nobody points at anything while a scene is only looked at.
    pub fn index(&self) -> &PieceIndex {
        self.index.get_or_init(|| PieceIndex::new(&self.piece))
    }
}
