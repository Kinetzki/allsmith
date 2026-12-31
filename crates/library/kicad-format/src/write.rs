//! Writes projects of KiCad 10, and single parts for its libraries.

mod board;
mod field;
mod file_names;
mod footprint;
mod grid;
mod ids;
mod layers;
mod list;
mod names;
mod nets;
mod number;
mod project;
mod schematic;
mod shape;
pub mod shapes;
mod simulation;
mod symbol;
mod tables;
mod text;

use std::sync::Arc;

use allsmith_electronics_model::{Angle, Footprint, LibraryRef, Side, Symbol};
use allsmith_electronics_state::{BoardState, CircuitState};
use thiserror::Error;

use crate::{
    LeftOut, PartModel,
    left_out::LeftOuts,
    source_words::{split, with_source},
    version::{BOARDS, Formats, PROGRAM, SYMBOLS},
};
pub(crate) use file_names::part_file_name;
use footprint::{Body, Link};
use grid::Grid;
use list::Lists;
use shapes::ShapeFolder;
use symbol::SymbolBody;

/// The version of KiCad whose files these are.
const PROGRAM_VERSION: &str = "10.0";
/// What KiCad has for the reference of a footprint in a library.
const NO_REFERENCE: &str = "REF**";

/// The files of a project, all of them new.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedProject {
    pub files: Vec<SavedFile>,
    /// Further files, whose contents only the project has.
    pub shapes: Vec<SavedShape>,
    /// What KiCad has no place for. It names the file that would have to hold it. As it stands in none, its line is 0.
    pub left_out: Vec<LeftOut>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedFile {
    /// Inside the new folder, with `/`.
    pub path: String,
    pub bytes: Vec<u8>,
}

/// The file of a 3D shape that KiCad has to find beside the board (A583).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedShape {
    /// Inside the new folder, with `/`.
    pub path: String,
    /// What the project calls its copy of the file.
    pub copy: String,
}

/// A part as a file for a library, and what KiCad has no place for.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedPart {
    /// Of the file, without its ending. Windows allows it whatever the part is called. KiCad knows a footprint by the
    /// name of its file, so the one inside has it, too. A symbol has its own name inside.
    pub name: String,
    pub text: String,
    pub left_out: Vec<LeftOut>,
}

/// A symbol and its model as two files for a library. They have the same name, and the one with the model ends in
/// `.lib`.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedSymbol {
    pub symbol: SavedPart,
    pub model: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SaveError {
    #[error("there is neither a circuit nor a board to save")]
    Empty,
    #[error("the areas of the board are not filled yet")]
    NotSettled,
    #[error("the board reaches further than the 2 metres that KiCad can count")]
    TooFar,
}

/// The files of a KiCad 10 project. One of circuit and board can be missing. The board has to be settled, so that KiCad
/// shows its copper areas as they are here. `footprints` are all of the project, because its circuit only knows their
/// ids.
pub fn write_project(
    name: &str,
    circuit: Option<&CircuitState>,
    board: Option<&BoardState>,
    footprints: &[Arc<Footprint>],
) -> Result<SavedProject, SaveError> {
    project::write(name, circuit, board, footprints)
}

/// A library with this one symbol.
pub fn write_symbol(symbol: &Symbol, keywords: &str) -> SavedPart {
    saved_symbol(symbol, keywords, &[])
}

/// The same with a model, whose file KiCad finds in `folder`. `others` are the names without their ending and the texts
/// of the files that lie there. The error says why the model cannot be written.
pub fn write_symbol_with_model(
    symbol: &Symbol,
    keywords: &str,
    model: &PartModel,
    folder: &str,
    others: &[(String, String)],
) -> Result<SavedSymbol, String> {
    let name = part_file_name(&symbol.name);
    let is_other = |file: &str| file.to_lowercase() != name.to_lowercase();
    let others: Vec<&str> = others.iter().filter(|(file, _)| is_other(file)).map(|(_, text)| text.as_str()).collect();
    let (fields, model) = simulation::of_symbol(symbol, model, &format!("{folder}/{name}.lib"), &others)?;
    Ok(SavedSymbol { symbol: saved_symbol(symbol, keywords, &fields), model })
}

fn saved_symbol(symbol: &Symbol, keywords: &str, simulation: &[(String, String)]) -> SavedPart {
    let (name, inside) = (part_file_name(&symbol.name), names::symbol_name(&symbol.name));
    let file = format!("{name}.kicad_sym");
    let (text, mut left_out) = symbol_library(&file, &[(inside.as_str(), symbol)], keywords, simulation);
    if names::is_changed(&inside, &symbol.name) {
        left_out.add_unwritten(names::OTHER_SYMBOLS, &file);
    }
    SavedPart { name, text, left_out: left_out.into_list() }
}

/// `symbols` come with their names in the library, in the order of these.
fn symbol_library(
    file: &str,
    symbols: &[(&str, &Symbol)],
    keywords: &str,
    simulation: &[(String, String)],
) -> (String, LeftOuts) {
    Lists::write(file, "kicad_symbol_lib", Grid::SYMBOL, |lists| {
        header(lists, &SYMBOLS);
        for (name, symbol) in symbols {
            let keywords = words(lists, symbol.source.as_ref(), keywords);
            SymbolBody { symbol, name, keywords: &keywords, simulation }.write(lists, name);
        }
    })
}

/// The file of a footprint in a library. It lists 3D shapes from files, because KiCad does not find them.
pub fn write_footprint(footprint: &Footprint, keywords: &str) -> SavedPart {
    write_footprint_with_shapes(footprint, keywords, &ShapeFolder::default())
}

/// The same with the 3D shapes whose files lie in this folder.
pub fn write_footprint_with_shapes(footprint: &Footprint, keywords: &str, shapes: &ShapeFolder) -> SavedPart {
    let name = part_file_name(&footprint.name);
    let file = format!("{name}.kicad_mod");
    let (text, mut left_out) = footprint_file(&file, footprint, &name, keywords, shapes);
    if names::is_changed(&name, &footprint.name) {
        left_out.add_unwritten(names::OTHER_FOOTPRINTS, &file);
    }
    SavedPart { name, text, left_out: left_out.into_list() }
}

fn footprint_file(
    file: &str,
    footprint: &Footprint,
    name: &str,
    keywords: &str,
    shapes: &ShapeFolder,
) -> (String, LeftOuts) {
    let seed = footprint.id.to_string();
    let link = Link::default();
    Lists::write(file, "footprint", Grid::FOOTPRINT, |lists| {
        lists.text(name);
        header(lists, &BOARDS);
        lists.named("layer", &Side::Front.copper().to_string());
        let words = words(lists, footprint.source.as_ref(), keywords);
        let body = Body {
            footprint,
            keywords: &words,
            reference: NO_REFERENCE,
            value: &footprint.name,
            seed: &seed,
            side: Side::Front,
            turned_by: Angle::ZERO,
            keepouts: &footprint.keepouts,
            keepout_grid: Grid::FOOTPRINT,
            presence: footprint.presence,
            is_fitted: true,
            only_on_board: false,
            link: &link,
            pads: &[],
            shapes,
        };
        body.write(lists);
    })
}

/// The words to find a part by, with the library that it was copied from behind them.
fn words(lists: &mut Lists, source: Option<&LibraryRef>, keywords: &str) -> String {
    let words = source.map_or_else(|| keywords.to_owned(), |source| with_source(keywords, source));
    if split(&words) != (keywords, source.cloned()) {
        lists.leave_out("libraries that parts were copied from");
    }
    words
}

/// `(version 20260206) (generator "allsmith") (generator_version "10.0")`
fn header(lists: &mut Lists, format: &Formats) {
    lists.list("version", |lists| lists.count(format.newest));
    lists.named("generator", PROGRAM);
    lists.named("generator_version", PROGRAM_VERSION);
}
