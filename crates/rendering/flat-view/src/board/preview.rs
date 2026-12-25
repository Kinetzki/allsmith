//! Draws a single footprint, such as one in a library.

use std::{collections::BTreeMap, sync::Arc};

use allsmith_electronics_model::{Angle, Board, BoardId, CopperLayer, Footprint, Layer, LooseId, Point, Side};
use allsmith_electronics_state::{BoardItem, BoardState, FootprintOwner, Outline, PlacedFootprint};
use allsmith_flat_scene::FlatScene;

use super::{
    draw_named,
    order::{self, Level},
    pad_numbers,
};
use crate::BoardView;

/// What KiCad writes for a footprint that belongs to no component yet.
const NO_REFERENCE: &str = "REF**";

/// All of its layers, drawn as on the front of a board, and the numbers of its pads.
pub fn draw(footprint: &Footprint) -> FlatScene {
    let board = Board::new(BoardId::new(), "", None);
    let placed = Arc::new(PlacedFootprint {
        owner: FootprintOwner::Loose(LooseId::new()),
        reference: NO_REFERENCE.into(),
        value: footprint.name.clone(),
        footprint: Arc::new(footprint.clone()),
        at: Point::ORIGIN,
        angle: Angle::ZERO,
        side: Side::Front,
        is_placed: true,
        is_locked: false,
        is_fitted: true,
        presence: footprint.presence,
        reference_place: None,
        value_place: None,
        nets: Vec::new(),
        copper_layers: board.copper_layers,
    });
    let state = BoardState {
        board: Arc::new(board),
        outline: Outline::Missing { reason: String::new() },
        footprints: vec![placed.clone()],
        open_connections: Vec::new(),
        areas: Vec::new(),
        bare_vias: BTreeMap::new(),
        problems: Vec::new(),
        is_settled: true,
    };
    let layers = order::from_below(None).into_iter().filter_map(|level| match level {
        Level::Layer(layer) => Some(layer),
        Level::Holes => None,
    });
    let top = Some(Layer::Copper(CopperLayer::FRONT));
    let view = BoardView { layers: layers.collect(), top, open_connections: false };
    draw_named(&state, &view, pad_numbers::draw(&placed), |item| match item {
        BoardItem::Pad { index, .. } => Some(format!("pad:{index}")),
        _ => None,
    })
}
