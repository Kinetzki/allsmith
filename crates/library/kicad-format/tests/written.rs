//! Circuits and boards on their way to KiCad and back.

// Shared with the tests of the reader.
#[path = "boards/compare.rs"]
mod compare;
#[path = "schematics/export.rs"]
mod export;
#[path = "boards/kicad.rs"]
mod kicad;
#[path = "boards/measured.rs"]
mod measured;
#[path = "schematics/netlist.rs"]
mod netlist;
#[path = "boards/ours.rs"]
mod ours;
#[path = "schematics/parts.rs"]
mod parts;
#[path = "boards/python.rs"]
mod python;

mod written {
    mod alike;
    mod board_form;
    mod boards;
    mod circuit_form;
    mod circuit_samples;
    mod circuits;
    mod circuits_in_kicad;
    mod everything;
    mod footprint_form;
    mod footprints;
    mod in_kicad;
    mod samples;
    mod support;
}
