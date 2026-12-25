//! A board of the size that has to work well (D39): four layers, 300 components and 5,000 pieces of track.

use std::sync::Arc;

use super::{Sample, track};
use crate::*;

pub const COMPONENTS: usize = 300;
pub const TRACKS: usize = 5_000;

/// Components stand in rows of twenty, on the page as well as on the board.
fn column_and_row(index: usize) -> (i64, i64) {
    ((index % 20) as i64, (index / 20) as i64)
}

pub fn circuit() -> Sample {
    let references: Vec<String> = (1..=COMPONENTS).map(|number| format!("R{number}")).collect();
    let mut sample = Sample::new().with("R", &references.iter().map(String::as_str).collect::<Vec<_>>());
    for (index, component) in sample.circuit.components.iter_mut().enumerate() {
        let (column, row) = column_and_row(index);
        Arc::make_mut(component).units[0].at = Point::um(25_400 * (column + 1), 25_400 * (row + 1));
    }
    sample
}

/// The place of a component in its row, this many micrometres further to the right.
pub fn place(sample: &Sample, index: usize, shift: i64) -> Placement {
    let (column, row) = column_and_row(index);
    Placement {
        component: sample.circuit.components[index].id,
        at: Point::um(5_000 + column * 6_000 + shift, 5_000 + row * 5_000),
        angle: Angle::ZERO,
        side: Side::Front,
        locked: false,
        reference_text: None,
        value_text: None,
    }
}

/// 1 mm of one of 200 nets. Up to number 6,000 there is room for them between the rows of components.
pub fn piece(index: usize) -> Track {
    let (column, row) = ((index % 100) as i64, (index / 100) as i64);
    let from = Point::um(4_000 + column * 1_150, 1_100 + row / 4 * 5_000 + row % 4 * 900);
    let layer = [CopperLayer::FRONT, CopperLayer::BACK][index % 2];
    let laid = track(&format!("N{}", index % 200), layer, &[from, from + Point::um(1_000, 0)]);
    (*laid[0]).clone()
}

pub fn board(sample: &Sample) -> Board {
    let mut board = Board::new(BoardId::new(), "Main", Some(sample.circuit.id));
    board.copper_layers = 4;
    board.outline =
        BoardOutline::Own { shapes: vec![Shape::Rectangle { from: Point::ORIGIN, to: Point::um(130_000, 90_000) }] };
    board.placements = (0..COMPONENTS).map(|index| Arc::new(place(sample, index, 0))).collect();
    board.tracks = (0..TRACKS).map(|index| Arc::new(piece(index))).collect();
    board
}
