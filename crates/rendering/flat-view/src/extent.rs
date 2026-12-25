//! How much of a scene is shown at first.

use std::sync::Arc;

use allsmith_electronics_model::Point;
use allsmith_flat_scene::{Piece, View};

/// Around everything, as a part of its larger side.
const ROOM: f64 = 0.05;
const LEAST_ROOM: f64 = 0.1;
/// Shown when there is nothing at all.
const EMPTY: View = View { min: [-50.0, -40.0], max: [50.0, 40.0] };

/// These places and everything that is drawn, with some room around it. In millimetres.
pub fn of(places: &[Point], pieces: &[Arc<Piece>]) -> View {
    let mut min = [f64::INFINITY; 2];
    let mut max = [f64::NEG_INFINITY; 2];
    let mut include = |place: [f64; 2], radius: f64| {
        for axis in 0..2 {
            min[axis] = min[axis].min(place[axis] - radius);
            max[axis] = max[axis].max(place[axis] + radius);
        }
    };
    places.iter().for_each(|place| include(place.mm(), 0.0));
    for piece in pieces {
        for [x1, y1, x2, y2, width] in piece.strokes.iter().map(|stroke| stroke.map(f64::from)) {
            include([x1, y1], width / 2.0);
            include([x2, y2], width / 2.0);
        }
        piece.corners.iter().for_each(|corner| include(corner.map(f64::from), 0.0));
    }
    let size = (max[0] - min[0]).max(max[1] - min[1]);
    if size < 0.0 {
        return EMPTY;
    }
    let room = (ROOM * size).max(LEAST_ROOM);
    View { min: min.map(|value| value - room), max: max.map(|value| value + room) }
}
