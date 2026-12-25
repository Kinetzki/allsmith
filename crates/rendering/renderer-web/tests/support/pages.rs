//! A made-up page, its encoded forms, and what is expected of its picture.

use allsmith_flat_scene::{Color, FlatScene, Pen, SceneUpdate, View};
use serde_json::Value;

pub const BACKGROUND: Color = [0, 16, 35, 255];
pub const PAD: Color = [200, 52, 52, 255];
pub const TRACK: Color = [77, 127, 196, 255];
pub const SYMBOL: Color = [242, 237, 161, 255];
/// Three fifths of (132, 132, 132) over the background.
pub const GRID_POINT: Color = [79, 86, 93, 255];

/// In the canvas of 1600 x 900 pixels a millimetre is 10 pixels, and the origin is in the middle.
const VIEW: View = View { min: [-76.0, -42.75], max: [76.0, 42.75] };

/// The area is half transparent green.
pub fn page(track_height: f64) -> FlatScene {
    let mut pads = Pen::new("pads", PAD);
    pads.item("pad").surface(&[[-40.0, -10.0], [-20.0, -10.0], [-20.0, 10.0], [-40.0, 10.0]], [[0, 1, 2], [0, 2, 3]]);
    let mut areas = Pen::new("areas", [0, 255, 0, 128]);
    areas.item("area").surface(&[[10.0, -30.0], [70.0, -30.0], [70.0, 30.0], [10.0, 30.0]], [[0, 1, 2], [0, 2, 3]]);
    let mut tracks = Pen::new("tracks", TRACK);
    tracks.item("track").stroke([20.0, track_height], [60.0, track_height], 2.0);
    let pieces = [pads, areas, tracks].into_iter().filter_map(Pen::finish).collect();
    FlatScene { background: BACKGROUND, view: VIEW, pieces }
}

/// Something from a library, 10 mm wide and 5 mm high, with its place in the lower left corner.
pub fn symbol() -> FlatScene {
    let mut body = Pen::new("body", SYMBOL);
    body.surface(&[[0.0, 0.0], [10.0, 0.0], [10.0, 5.0], [0.0, 5.0]], [[0, 1, 2], [0, 2, 3]]);
    FlatScene { background: PAD, view: VIEW, pieces: body.finish().into_iter().collect() }
}

pub fn whole(scene: FlatScene) -> Vec<u8> {
    SceneUpdate::from(scene).encode().expect("the scene can be encoded")
}

/// From one scene to another.
pub fn change(from: &FlatScene, to: &FlatScene) -> Vec<u8> {
    let known = from.pieces.iter().map(|piece| (piece.name.clone(), piece.mark)).collect();
    to.update_for(&known).encode().expect("the update can be encoded")
}

#[track_caller]
pub fn assert_colors<const N: usize>(pixels: &Value, expected: [(&str, Color); N]) {
    for (place, color) in expected {
        let actual: [u8; 4] = serde_json::from_value(pixels[place].clone()).expect("a pixel has four channels");
        let is_equal = actual.iter().zip(color).all(|(a, b)| a.abs_diff(b) <= 2);
        assert!(is_equal, "{actual:?} instead of {color:?} at the {place}");
    }
}
