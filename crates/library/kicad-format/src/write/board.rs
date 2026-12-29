//! The file of a board.

mod area;
mod component;
mod copper;
mod setup;
mod sheet;
mod slits;
mod stackup;

use std::collections::BTreeMap;

use allsmith_electronics_model::{Area, AreaId, Board, BoardOutline, Layer, LayerDrawing, LayerSet, Length, Shape};
use allsmith_electronics_state::{BoardState, FilledArea, Outline};

pub(super) use component::{ComponentLink, ComponentLinks, PinLink};

use super::{SaveError, header, ids::derived, list::Lists, names::Names, shape::Owner};
use crate::{left_out::LeftOuts, version::BOARDS};
use sheet::Sheet;

/// Of the lines that KiCad draws an edge with.
const EDGE_PEN: Length = Length::from_um(50);

/// `file` is how messages call it.
pub(super) fn write(
    file: &str,
    state: &BoardState,
    names: &Names,
    links: &ComponentLinks,
) -> Result<(String, LeftOuts), SaveError> {
    if !state.is_settled {
        return Err(SaveError::NotSettled);
    }
    let sheet = Sheet::around(sheet::content(state)).ok_or(SaveError::TooFar)?;
    Ok(Lists::write(file, "kicad_pcb", sheet.grid(), |lists| write_contents(lists, state, &sheet, names, links)))
}

fn write_contents(lists: &mut Lists, state: &BoardState, sheet: &Sheet, names: &Names, links: &ComponentLinks) {
    let board = &state.board;
    header(lists, &BOARDS);
    setup::write_general(lists, board.thickness);
    sheet.write(lists);
    lists.layer_table(board.copper_layers, used_layers(state));
    setup::write(lists, board);
    for placed in &state.footprints {
        component::write(lists, placed, names, links, sheet.grid());
    }
    write_edge(lists, state);
    write_drawings(lists, board, names);
    board.tracks.iter().for_each(|track| copper::write_track(lists, track, &names.nets));
    board.vias.iter().for_each(|via| copper::write_via(lists, state, via, &names.nets));
    write_areas(lists, state, names);
    for _ in &board.accepted {
        lists.leave_out("accepted problems");
    }
    lists.flag("embedded_fonts", false);
}

/// The shapes that someone drew as the edge of the board.
fn own_edge(board: &Board) -> &[Shape] {
    if let BoardOutline::Own { shapes } = &board.outline { shapes } else { &[] }
}

/// As drawn, or the outline that was worked out from something else than drawings.
fn write_edge(lists: &mut Lists, state: &BoardState) {
    let board = &state.board;
    let worked_out = match &state.outline {
        Outline::Closed { edge, cutouts } if own_edge(board).is_empty() && !has_edge_in_footprints(state) => {
            std::iter::once(edge).chain(cutouts).map(|ring| Shape::Polygon { points: ring.clone() }).collect()
        }
        _ => Vec::new(),
    };
    for (index, shape) in own_edge(board).iter().chain(&worked_out).enumerate() {
        let drawing = LayerDrawing { layer: Layer::Edge, shape: shape.clone(), width: EDGE_PEN, filled: false };
        let id = |piece: usize| derived(&format!("{}:edge:{index}:{piece}", board.id));
        lists.drawing(Owner::Board, &drawing, None, id);
    }
}

fn has_edge_in_footprints(state: &BoardState) -> bool {
    let mut drawings = state.footprints.iter().flat_map(|placed| &placed.footprint.drawings);
    drawings.any(|drawing| drawing.layer == Layer::Edge)
}

fn write_drawings(lists: &mut Lists, board: &Board, names: &Names) {
    for drawing in &board.drawings {
        let net = drawing.net.as_ref().filter(|_| drawing.drawing.layer.copper().is_some());
        let net = net.map(|net| names.nets.written(net));
        let own = drawing.id.to_string();
        let id = |piece: usize| if piece == 0 { own.clone() } else { derived(&format!("{own}:{piece}")) };
        lists.drawing(Owner::Board, &drawing.drawing, net.as_deref(), id);
    }
    for text in &board.texts {
        // KiCad hides only texts of footprints, and this one would be seen.
        if text.text.place.hidden {
            lists.leave_out("hidden texts on the board");
            continue;
        }
        lists.list("gr_text", |lists| {
            lists.drawn(&text.text.text, &[]);
            lists.standing(text.text.layer, &text.text.place, &text.id.to_string());
        });
    }
}

fn write_areas(lists: &mut Lists, state: &BoardState, names: &Names) {
    let mut filled: BTreeMap<AreaId, Vec<&FilledArea>> = BTreeMap::new();
    for area in &state.areas {
        filled.entry(area.area).or_default().push(area);
    }
    for area in &state.board.areas {
        let area: &Area = area;
        area::write(lists, area, filled.get(&area.id).map_or(&[], Vec::as_slice), &names.nets);
    }
}

/// Those that anything on the board lies on.
fn used_layers(state: &BoardState) -> LayerSet {
    let board = &state.board;
    let drawn = board.drawings.iter().map(|drawing| drawing.drawing.layer);
    let written = board.texts.iter().map(|text| text.text.layer);
    let on_board = drawn.chain(written).collect::<LayerSet>();
    let areas = board.areas.iter().map(|area| area.layers);
    let in_footprints = state.footprints.iter().map(|placed| {
        let footprint = &placed.footprint;
        let texts = footprint.texts.iter().chain([&footprint.reference_text, &footprint.value_text]);
        let single = footprint.drawings.iter().map(|drawing| drawing.layer).chain(texts.map(|text| text.layer));
        let sets = footprint.pads.iter().map(|pad| pad.layers).chain(footprint.keepouts.iter().map(|area| area.layers));
        placed.layers(sets.fold(single.collect(), LayerSet::and))
    });
    areas.chain(in_footprints).fold(on_board, LayerSet::and)
}
