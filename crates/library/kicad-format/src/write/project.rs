//! All files of a project, and the one with its settings.

mod patterns;
mod settings;

use std::{collections::BTreeSet, sync::Arc};

use allsmith_electronics_model::{Footprint, FootprintId, Symbol};
use allsmith_electronics_state::{BoardState, CircuitState};

use super::{
    SaveError, SavedFile, SavedProject, SavedShape, board, footprint_file, names, schematic, symbol_library, tables,
};
use crate::left_out::LeftOuts;
use names::Names;

pub(super) fn write(
    name: &str,
    circuit: Option<&CircuitState>,
    board: Option<&BoardState>,
    footprints: &[Arc<Footprint>],
) -> Result<SavedProject, SaveError> {
    if circuit.is_none() && board.is_none() {
        return Err(SaveError::Empty);
    }
    let footprints = names::all_footprints(footprints, board);
    let names = Names::new(name, circuit, board, &footprints);
    let project = &names.project;
    let shape = |(copy, file): (&String, &String)| SavedShape {
        path: format!("{project}.3dshapes/{file}"),
        copy: copy.clone(),
    };
    let shapes = names.shapes.files.iter().map(shape).collect();
    let mut saved = SavedProject { files: Vec::new(), shapes, left_out: Vec::new() };
    let mut add = |path: String, (text, left_out): (String, LeftOuts)| {
        saved.left_out.extend(left_out.into_list());
        saved.files.push(SavedFile { path, bytes: text.into_bytes() });
    };

    let settings = format!("{project}.kicad_pro");
    let mut changes = names::note_changes(&names, circuit, &footprints, &settings);
    if let Some(state) = board {
        settings::note_rules(&mut changes, &state.board.rules, &settings);
    }
    let schematic = circuit.map(|state| schematic::write(state, &names));
    let (sheets, files, links) =
        schematic.map(|schematic| (schematic.sheets, schematic.files, schematic.links)).unwrap_or_default();
    add(settings, (settings::write(&names, &sheets, board), changes));
    for (file, written) in files {
        add(file, written);
    }
    if let Some(state) = board {
        let path = format!("{project}.kicad_pcb");
        let written = board::write(&path, state, &names, &links)?;
        add(path, written);
    }
    let symbols = circuit.into_iter().flat_map(|state| state.symbols.values());
    let mut symbols: Vec<(&str, &Symbol)> =
        symbols.map(|symbol| (names.symbol_in_library(symbol.id), &**symbol)).collect();
    if !symbols.is_empty() {
        symbols.sort_by_key(|(name, _)| *name);
        add("sym-lib-table".to_owned(), (tables::symbols(project), LeftOuts::default()));
        let library = format!("{project}.kicad_sym");
        let written = symbol_library(&library, &symbols, "", &[]);
        add(library, written);
    }
    if !footprints.is_empty() {
        add("fp-lib-table".to_owned(), (tables::footprints(project), LeftOuts::default()));
    }
    let on_board = board.into_iter().flat_map(|state| &state.footprints).map(|placed| placed.footprint.id);
    let on_board: BTreeSet<FootprintId> = on_board.collect();
    for footprint in footprints {
        let name = names.footprint_in_library(footprint.id);
        let file = format!("{project}.pretty/{name}.kicad_mod");
        let (text, left_out) = footprint_file(&file, footprint, name, "", &names.shapes);
        // The board has listed the same already.
        let left_out = if on_board.contains(&footprint.id) { LeftOuts::default() } else { left_out };
        add(file, (text, left_out));
    }
    Ok(saved)
}
