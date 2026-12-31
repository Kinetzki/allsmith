//! Translates between KiCad's files and our documents. Nothing here performs I/O.
//!
//! Only this crate knows KiCad's formats, and that its y points down.

mod board;
mod buses;
mod compact;
mod effects;
mod error;
mod escapes;
mod footprint;
mod geometry;
mod kinds;
mod layers;
mod left_out;
mod measures;
mod net_names;
mod project;
mod reader;
mod runs;
mod schematic;
mod settings;
mod shape_fields;
mod simulation;
mod source_words;
mod stroke;
mod symbol;
#[cfg(feature = "testing")]
pub mod testing;
mod text_box;
mod version;
mod write;

pub use compact::SymbolFile;
pub use error::{KicadError, LeftOut};
pub use project::{Difference, KicadProject, PadNets, ProjectError, Property, read_project};
pub use reader::MAX_BYTES;
pub use simulation::{ModelFiles, ModelPlace, PartModel, SymbolSimulation};
pub use write::{
    SaveError, SavedFile, SavedPart, SavedProject, SavedShape, SavedSymbol,
    shapes::{ShapeFolder, shape_file_names},
    write_footprint, write_footprint_with_shapes, write_project, write_symbol, write_symbol_with_model,
};

use allsmith_electronics_model::{ComponentModel, Footprint, Symbol};

/// A file of KiCad and the name by which errors call it.
#[derive(Debug, Clone, Copy)]
pub struct Source<'a> {
    pub file: &'a str,
    pub text: &'a str,
}

/// What was read, and what allsmith does not know and therefore left out (D48).
#[derive(Debug, Clone, PartialEq)]
pub struct Reading<T> {
    pub item: T,
    pub left_out: Vec<LeftOut>,
}

/// A part and the words to find it by in a library.
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryPart<T> {
    pub part: T,
    pub keywords: String,
    /// Only a symbol says something about it.
    pub simulation: SymbolSimulation,
    /// The 3D shapes of a footprint that lie outside KiCad's folder. They are not among those of the footprint, because
    /// only the caller can know whether their files are there.
    pub other_shapes: Vec<OtherShape>,
}

/// A 3D shape with a file that KiCad's folder does not have.
#[derive(Debug, Clone, PartialEq)]
pub struct OtherShape {
    /// As the footprint names the file, with `/`.
    pub path: String,
    /// Called like its file, with the source and the licence that the footprint names.
    pub shape: ComponentModel,
    /// How many of the footprint's own shapes stand before it.
    pub after: usize,
}

/// One for each symbol. One that cannot be read does not keep the others back; its error stands in its place.
pub type Symbols = Vec<Result<Reading<LibraryPart<Symbol>>, KicadError>>;

/// All symbols of a library, also those derived from others in it.
pub fn read_symbols(source: Source<'_>) -> Result<Symbols, KicadError> {
    symbol::read_library(source)
}

/// The same for a library that has a file for each symbol, as KiCad keeps its own. A file that cannot be read has its
/// error among the symbols.
pub fn read_symbol_files(sources: &[Source<'_>]) -> Symbols {
    symbol::read_files(sources)
}

/// Cuts a library into one file for each symbol, shortened to what reads the same.
pub fn split_symbols(source: Source<'_>) -> Result<Vec<SymbolFile>, KicadError> {
    symbol::split(source)
}

pub fn read_footprint(source: Source<'_>) -> Result<Reading<LibraryPart<Footprint>>, KicadError> {
    footprint::read(source)
}

/// The file of a footprint, shortened to what reads the same.
pub fn shorten_footprint(source: Source<'_>) -> Result<String, KicadError> {
    compact::compact(source, "footprint")
}
