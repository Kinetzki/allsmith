//! Makes the documents once the whole file is read.

use allsmith_electronics_model::{Board, BoardId, BoardOutline, Shape, check, limits::MAX_NAME_CHARS};

use super::{
    BoardFile, area,
    common::Common,
    contents::Contents,
    refusals::{Refusals, shared},
    share::{Shared, share},
};
use crate::{Reading, settings::Settings};

const ENDING: &str = ".kicad_pcb";
/// For a file that is called nothing but its ending.
const NAMELESS: &str = "Board";

pub fn complete(contents: Contents<'_>, settings: &Settings, file: &str) -> Reading<BoardFile> {
    let Contents { common: Common { setup, copper_layers, nets, left_out, .. }, mut items, .. } = contents;
    items.move_to_origin(setup.origin);
    let names = nets.new_names(items.nets_at_pads());
    items.rename_nets(&names);

    let mut refusals = Refusals::new(file);
    let placed = refusals.sorted_out(items.footprints, "footprints", |placed| {
        check::footprint(&placed.footprint).and_then(|()| check::loose_footprint(&placed.loose))
    });
    let Shared { loose, links, footprints } = share(placed);
    let edge = refusals.sorted_out(items.edge, "pieces of the edge", check_edge);
    let tracks = refusals.sorted_out(items.tracks, "tracks", |track| check::track(track, copper_layers));
    let vias = refusals.sorted_out(items.vias, "vias", |via| check::via(via, copper_layers));
    let mut areas = refusals.sorted_out(items.areas, "areas", check::area);
    area::tell_apart(&mut areas);
    let texts = refusals.sorted_out(items.texts, "texts", check::board_text);
    let drawings = refusals.sorted_out(items.drawings, "drawings", check::board_drawing);
    let board = Board {
        id: BoardId::new(),
        name: name_of(file),
        left_out_of_export: false,
        circuit: None,
        outline: if edge.is_empty() { BoardOutline::None } else { BoardOutline::Own { shapes: edge } },
        thickness: setup.thickness,
        copper_layers,
        copper_thickness: setup.copper_thickness,
        rules: names.rules(settings),
        openings: setup.openings,
        placements: Vec::new(),
        loose,
        tracks: shared(tracks),
        vias: shared(vias),
        areas: shared(areas),
        texts: shared(texts),
        drawings: shared(drawings),
        accepted: Vec::new(),
    };
    let mut left_out = left_out.into_list();
    left_out.extend(refusals.into_list());
    left_out.sort_by_key(|entry| entry.line);
    Reading { item: BoardFile { board, footprints, links }, left_out }
}

/// What the model has against a piece of the edge, it only says about a board.
fn check_edge(piece: &Shape) -> Result<(), String> {
    let mut board = Board::new(BoardId::new(), NAMELESS, None);
    board.outline = BoardOutline::Own { shapes: vec![piece.clone()] };
    check::board(&board).map_err(|reason| reason.to_string().replace("outline.shapes[0].", ""))
}

fn name_of(file: &str) -> String {
    let name = file.rsplit(['/', '\\']).next().unwrap_or(file);
    let name = name.strip_suffix(ENDING).unwrap_or(name).trim();
    let name: String = name.chars().filter(|letter| !letter.is_control()).take(MAX_NAME_CHARS).collect();
    if name.is_empty() { NAMELESS.to_owned() } else { name }
}
