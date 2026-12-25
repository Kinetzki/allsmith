use allsmith_electronics_model::{Footprint, Symbol};
use allsmith_kicad_format::{LeftOut, LibraryPart, Reading, Source, read_footprint, read_symbols};

pub const FILE: &str = "part";
pub const AMPLIFIERS: &str = include_str!("files/amplifiers.kicad_sym");
pub const SWITCH_OF_KICAD_8: &str = include_str!("files/switch-of-kicad-8.kicad_sym");
pub const PLUG: &str = include_str!("files/plug.kicad_mod");

pub fn source(text: &str) -> Source<'_> {
    Source { file: FILE, text }
}

pub fn symbols_in(text: &str) -> Vec<Reading<LibraryPart<Symbol>>> {
    read_symbols(source(text)).unwrap().into_iter().map(Result::unwrap).collect()
}

/// The library of KiCad 10 with the symbol `S`. Its contents begin on the second line.
pub fn library(contents: &str) -> String {
    format!("(kicad_symbol_lib (version 20251024) (symbol \"S\"\n{contents}))")
}

pub fn symbol(contents: &str) -> Reading<LibraryPart<Symbol>> {
    let mut symbols = symbols_in(&library(contents));
    assert_eq!(symbols.len(), 1);
    symbols.remove(0)
}

/// The file of KiCad 10 with the footprint `F`. Its contents begin on the second line.
pub fn footprint_file(contents: &str) -> String {
    format!("(footprint \"F\" (version 20260206) (layer \"F.Cu\")\n{contents})")
}

pub fn footprint(contents: &str) -> Reading<LibraryPart<Footprint>> {
    read_footprint(source(&footprint_file(contents))).unwrap()
}

/// What was left out, how often, and the line of the first one.
pub fn summary(left_out: &[LeftOut]) -> Vec<(&str, u32, u32)> {
    assert!(left_out.iter().all(|entry| entry.file == FILE));
    left_out.iter().map(|entry| (entry.what.as_str(), entry.count, entry.line)).collect()
}
