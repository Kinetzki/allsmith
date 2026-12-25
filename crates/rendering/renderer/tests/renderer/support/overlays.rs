//! What lies above a flat scene, and scenes to lay it on.

use allsmith_flat_scene::{Color, FlatScene, Pen};
use allsmith_renderer::{Guide, Pose};

use super::{GREEN, RED, YELLOW, rectangle, scene, surface};

/// How selected items and the one under the pointer are tinted.
pub const SELECTED: Color = [64, 156, 255, 191];
pub const HOVER: Color = [255, 176, 46, 153];

pub fn shifted(shift: [f64; 2]) -> Pose {
    Pose { shift, ..Pose::default() }
}

pub fn guide(color: Color, strokes: impl IntoIterator<Item = [f32; 5]>) -> Guide {
    Guide { color, strokes: strokes.into_iter().collect() }
}

pub fn names<const N: usize>(items: [&str; N]) -> Vec<String> {
    items.map(str::to_owned).into()
}

/// A bar and a shorter leg on its left end, which tells turned from mirrored.
pub fn symbol() -> FlatScene {
    scene([surface("bar", RED, [20.0, 10.0], [60.0, 20.0]), surface("leg", GREEN, [20.0, 20.0], [30.0, 40.0])])
}

/// Two pads with a text on each, and a track that runs below both.
pub fn board() -> FlatScene {
    let mut pads = Pen::new("pads", RED);
    rectangle(pads.item("left pad"), [-60.0, -10.0], [-20.0, 10.0]);
    rectangle(pads.item("right pad"), [20.0, -10.0], [60.0, 10.0]);
    let mut texts = Pen::new("texts", YELLOW);
    texts.item("left text").stroke([-45.0, -0.5], [-35.0, -0.5], 5.0);
    texts.item("right text").stroke([35.0, -0.5], [45.0, -0.5], 5.0);
    scene([surface("track", GREEN, [-100.0, -5.0], [100.0, 5.0]), pads.finish().unwrap(), texts.finish().unwrap()])
}
