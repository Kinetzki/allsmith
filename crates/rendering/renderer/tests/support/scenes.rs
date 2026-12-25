//! Flat scenes with known places.

use std::sync::Arc;

use allsmith_flat_scene::{FlatScene, Pen, Piece, View};

/// In a picture of 400 x 400 pixels one millimetre is one pixel, and the origin is in the middle.
const VIEW: View = View { min: [-190.0; 2], max: [190.0; 2] };

pub fn scene(pieces: impl IntoIterator<Item = Arc<Piece>>) -> FlatScene {
    FlatScene { background: [0, 16, 35, 255], view: VIEW, pieces: pieces.into_iter().collect() }
}

/// Two triangles that meet in the diagonal from `min` to `max`.
pub fn rectangle(pen: &mut Pen, min: [f64; 2], max: [f64; 2]) {
    pen.surface(&[min, [max[0], min[1]], max, [min[0], max[1]]], [[0, 1, 2], [0, 2, 3]]);
}
