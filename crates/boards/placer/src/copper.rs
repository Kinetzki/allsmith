//! Copper on the board that belongs to no component.

use allsmith_electronics_model::{Board, Bounds, CopperLayer, NetName, Patch, Point};

use crate::{
    cover::{STEP, cover, ring},
    strips::outer_layers,
};

/// Copper that only pads of the same net may touch, or a place where no pad may lie.
pub struct Obstacle {
    /// Together with the distance to be kept.
    pub area: Bounds,
    pub net: Option<NetName>,
    /// On the front and on the back. On neither when it lies between them, where only drilled pads reach.
    pub is_on: [bool; 2],
}

/// Of a slanted line.
const MOST_PIECES: i64 = 1_000;

/// Tracks, vias, drawings and texts, which pads of other nets must not come near.
pub fn obstacles(board: &Board) -> Vec<Obstacle> {
    let rules = &board.rules;
    let widest = rules.classes.iter().map(|named| named.class.clearance).fold(rules.default.clearance, Ord::max);
    let gap = widest.max(rules.minimum.clearance).nm();
    let only = |layer: CopperLayer| outer_layers(|other| other == layer);
    let mut found = Vec::new();
    let mut add = |areas: Vec<Bounds>, net: &Option<NetName>, is_on: [bool; 2]| {
        found.extend(areas.into_iter().map(|area| Obstacle { area: area.grown(gap), net: net.clone(), is_on }));
    };
    for track in &board.tracks {
        add(rectangles(&Patch::line(track.from, track.to, track.width.nm())), &track.net, only(track.layer));
    }
    for via in &board.vias {
        let disc = Patch::disc(via.at, via.diameter.nm() / 2);
        add(rectangles(&disc), &via.net, outer_layers(|layer| via.reaches(layer)));
    }
    for drawn in &board.drawings {
        if let Some(layer) = drawn.drawing.layer.copper() {
            add(drawn.drawing.patches().iter().flat_map(rectangles).collect(), &drawn.net, only(layer));
        }
    }
    for text in &board.texts {
        // As a whole, because nothing fits between its letters.
        if let Some(layer) = text.text.layer.copper() {
            add(Bounds::around(&text.text.patches("", "")).into_iter().collect(), &None, only(layer));
        }
    }
    found
}

/// That together cover a patch.
fn rectangles(patch: &Patch) -> Vec<Bounds> {
    let core = match patch.core[..] {
        [at] => vec![Bounds { min: at, max: at }],
        [from, to] => short_pieces(from, to).filter_map(Bounds::of).collect(),
        _ => cover(&ring(&patch.core)),
    };
    core.into_iter().map(|area| area.grown(patch.radius)).collect()
}

/// The rectangle around a long slanted line would take far more than the line itself.
fn short_pieces(from: Point, to: Point) -> impl Iterator<Item = [Point; 2]> {
    let [x, y] = [to.x - from.x, to.y - from.y];
    let count = if x == 0 || y == 0 { 1 } else { (x.abs().min(y.abs()) / STEP + 1).min(MOST_PIECES) };
    let at = move |piece: i64| Point::nm(from.x + x * piece / count, from.y + y * piece / count);
    (0..count).map(move |piece| [at(piece), at(piece + 1)])
}
