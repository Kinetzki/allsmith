//! Where components wait that have no place on the board yet (A129).

use allsmith_electronics_model::{Bounds, Point};
use allsmith_electronics_state::{Outline, PlacedFootprint};

/// Between the board and the first component.
const DISTANCE: i64 = 5_000_000;
const GAP: i64 = 1_000_000;
/// Of a column, unless the board is higher.
const HEIGHT: i64 = 50_000_000;

/// Lines them up in columns to the right of the board, from top to bottom in the order of the circuit.
pub fn lay_beside(outline: &Outline, footprints: &mut [PlacedFootprint]) {
    let board = match outline {
        Outline::Closed { edge, .. } => Bounds::of(edge.iter().copied()),
        Outline::Missing { .. } => {
            footprints.iter().filter(|footprint| footprint.is_placed).filter_map(extent).reduce(Bounds::and)
        }
    };
    let (left, top, height) = match board {
        Some(board) => (board.max.x + DISTANCE, board.max.y, board.height().max(HEIGHT)),
        None => (0, 0, HEIGHT),
    };
    let (mut x, mut y, mut width) = (left, top, 0);
    for footprint in footprints.iter_mut().filter(|footprint| !footprint.is_placed) {
        let Some(size) = extent(footprint) else { continue };
        if y < top && y - size.height() < top - height {
            (x, y, width) = (x + width + GAP, top, 0);
        }
        footprint.at = Point::nm(x, y) - Point::nm(size.min.x, size.max.y) + footprint.at;
        y -= size.height() + GAP;
        width = width.max(size.width());
    }
}

/// Everything of it that is on the board, texts aside.
fn extent(footprint: &PlacedFootprint) -> Option<Bounds> {
    let pads = footprint.pads().flat_map(|pad| pad.copper.into_iter().chain(pad.hole));
    let drawings = footprint.drawings().flat_map(|(_, patches)| patches);
    pads.chain(drawings).filter_map(|patch| patch.bounds()).reduce(Bounds::and)
}
