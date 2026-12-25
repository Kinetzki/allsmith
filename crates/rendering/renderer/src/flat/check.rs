//! Refuses scenes that would read outside their arrays or spoil the picture with numbers that are not finite. Problems
//! are given in words.

use allsmith_flat_scene::{Piece, View};

use crate::scene::MAX_ARRAY_BYTES;

pub(super) fn check_view(view: &View) -> Result<(), String> {
    let is_visible = (0..2).all(|axis| {
        let (min, max) = (view.min[axis], view.max[axis]);
        (min as f32).is_finite() && (max as f32).is_finite() && min < max
    });
    if is_visible { Ok(()) } else { Err("the part to be shown is empty or not finite".to_owned()) }
}

pub(super) fn check_piece(piece: &Piece) -> Result<(), String> {
    find_problem(piece).map_or(Ok(()), |problem| Err(format!("piece {:?} {problem}", piece.name)))
}

fn find_problem(piece: &Piece) -> Option<String> {
    let Piece { items, strokes, stroke_items, corners, triangles, triangle_items, .. } = piece;
    let largest = [size_of_val(&strokes[..]), size_of_val(&corners[..]), size_of_val(&triangles[..])];
    if largest.iter().any(|bytes| *bytes > MAX_ARRAY_BYTES) {
        return Some("is too large".to_owned());
    }
    for (shape, count, item_count) in
        [("strokes", strokes.len(), stroke_items.len()), ("triangles", triangles.len(), triangle_items.len())]
    {
        if count != item_count {
            return Some(format!("has {count} {shape}, but the items of {item_count}"));
        }
    }
    if strokes.iter().flatten().chain(corners.iter().flatten()).any(|number| !number.is_finite()) {
        return Some("has a number that is not finite".to_owned());
    }
    if let Some(corner) = triangles.iter().flatten().find(|corner| **corner as usize >= corners.len()) {
        return Some(format!("uses corner {corner}, but has only {}", corners.len()));
    }
    let is_missing = |item: &&u32| **item != Piece::NO_ITEM && **item as usize >= items.len();
    if let Some(item) = stroke_items.iter().chain(triangle_items).flatten().find(is_missing) {
        return Some(format!("uses item {item}, but has only {}", items.len()));
    }
    None
}
