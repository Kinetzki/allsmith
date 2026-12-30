use std::sync::Arc;

use allsmith_flat_scene::Piece;

use super::Names;

/// A piece from which some items were lifted. Both parts are only drawn, so nothing in them belongs to an item.
#[derive(Clone)]
pub(super) struct Parts {
    pub whole: Arc<Piece>,
    pub lifted: Arc<Piece>,
    /// What stays in the scene.
    pub rest: Arc<Piece>,
}

impl Parts {
    /// Nothing when the piece has none of the items.
    pub fn of(whole: &Arc<Piece>, items: &Names) -> Option<Self> {
        let is_meant = items.find_in(whole)?;
        let is_lifted = |item: u32| is_meant.get(item as usize) == Some(&true);
        let lifted = Arc::new(extract(whole, is_lifted));
        let rest = Arc::new(extract(whole, |item| !is_lifted(item)));
        Some(Self { whole: Arc::clone(whole), lifted, rest })
    }
}

/// The shapes of a piece whose items fulfil a condition.
pub(super) fn extract(piece: &Piece, is_wanted: impl Fn(u32) -> bool) -> Piece {
    let strokes = piece.strokes.iter().zip(&piece.stroke_items).filter(|(_, [item])| is_wanted(*item));
    let strokes: Vec<_> = strokes.map(|(stroke, _)| *stroke).collect();
    let triangles = piece.triangles.iter().zip(&piece.triangle_items).filter(|(_, [item])| is_wanted(*item));
    let triangles: Vec<_> = triangles.map(|(corners, _)| *corners).collect();
    Piece {
        name: piece.name.clone(),
        mark: piece.mark,
        color: piece.color,
        items: Vec::new(),
        stroke_items: vec![[Piece::NO_ITEM]; strokes.len()],
        strokes,
        corners: piece.corners.clone(),
        triangle_items: vec![[Piece::NO_ITEM]; triangles.len()],
        triangles,
    }
}
