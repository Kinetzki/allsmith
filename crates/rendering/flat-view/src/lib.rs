//! Draws pages, boards and single parts as flat scenes, and pages as PDF. Nothing here performs I/O.

mod board;
mod colors;
mod extent;
mod page;
mod parallel;
mod pdf;
mod surface;

use allsmith_electronics_model::{Footprint, Layer, LayerSet, PageId, Symbol, Turn};
use allsmith_electronics_state::{BoardState, CircuitState};
use allsmith_flat_scene::FlatScene;
pub use board::OuterSide;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A page of the circuit. Nothing when it has no such page.
///
/// What is drawn for a `PageItem` or `BoardItem` carries that item's name.
pub fn page(state: &CircuitState, page: PageId) -> Option<FlatScene> {
    state.circuit.page(page).map(|page| page::draw(state, page))
}

/// The pages of a circuit as a PDF, each on a white sheet of its size. The texts on them can be searched.
///
/// The same circuit gives the same bytes. They tell neither when nor by whom they were written.
pub fn pdf(state: &CircuitState) -> Vec<u8> {
    pdf::write(state)
}

/// Which layers of a board are drawn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct BoardView {
    pub layers: LayerSet,
    /// Drawn above all others.
    #[serde(default)]
    pub top: Option<Layer>,
    /// As thin lines between what is not joined yet.
    #[serde(default = "yes")]
    pub open_connections: bool,
}

fn yes() -> bool {
    true
}

pub fn board(state: &BoardState, view: &BoardView) -> FlatScene {
    board::draw(state, view)
}

/// What is seen of the finished board from outside: on its front, and on its back. It lies where `board` draws it, and is
/// seen from the front on both sides.
///
/// Lines without a width are left out, because nothing is made of them.
pub fn outside(state: &BoardState) -> [OuterSide; 2] {
    board::outside(state)
}

/// One unit of a symbol as it would stand on a page, placed at (0, 0). A unit that the symbol does not have gives an
/// empty scene.
///
/// Its pins carry the names `pin:<number>`. Nothing else can be pointed at.
pub fn symbol(symbol: &Symbol, unit: u16, turn: Turn, mirrored: bool) -> FlatScene {
    page::draw_symbol(symbol, unit, turn, mirrored)
}

/// A footprint as it would lie on the front of a board, placed at (0, 0), with the numbers of its pads on them.
///
/// Its pads carry the names `pad:<index>`, counted from 0. Nothing else can be pointed at.
pub fn footprint(footprint: &Footprint) -> FlatScene {
    board::draw_footprint(footprint)
}
