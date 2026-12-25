//! T-LIB-06: a packed library that is missing or damaged is no more than unavailable.

use std::fs;

use allsmith_electronics_model::LibraryRef;
use allsmith_part_library::{LibraryError, PartKind, PartLibrary, PartSource, Query};

use crate::support::{Kicad, find, footprint, many_symbols, open, symbol, symbols_file};

const MISSING: &str = "the file kicad.parts with KiCad's symbols and footprints is missing";
const DAMAGED: &str = "the file kicad.parts with KiCad's symbols and footprints is damaged";
const OTHER: &str = "the file kicad.parts with KiCad's symbols and footprints belongs to another version of allsmith";

fn packed(kicad: &Kicad) -> Vec<u8> {
    kicad.write("symbols/Device.kicad_sym", &symbols_file(&symbol("R", "Resistor", "", &["1", "2"])));
    kicad.write("footprints/Pack.pretty/SO-8.kicad_mod", &footprint("SO-8", "Eight legs", &["1", "2"]));
    kicad.pack().unwrap().file
}

fn unavailable(reason: &str) -> LibraryError {
    LibraryError::Unavailable { reason: reason.to_owned() }
}

fn search(library: &PartLibrary) -> Result<u32, LibraryError> {
    let query = Query { kind: PartKind::Symbol, text: "resistor".to_owned(), page: 0 };
    library.search(&query).map(|page| page.total)
}

#[test]
fn t_lib_06_a_missing_file_is_looked_for_again_at_the_next_call() {
    let kicad = Kicad::new();
    let file = packed(&kicad);
    let library = open(&kicad.packed());
    let resistor = LibraryRef::new("Device", "R");
    assert_eq!(search(&library), Err(unavailable(MISSING)));
    assert_eq!(library.symbol(&resistor), Err(unavailable(MISSING)));
    fs::write(kicad.packed(), file).unwrap();
    assert_eq!(search(&library), Ok(1));
    assert_eq!(library.symbol(&resistor).unwrap().name, "R");
}

#[test]
fn t_lib_06_a_file_that_is_not_ours_is_unavailable() {
    let kicad = Kicad::new();
    let file = packed(&kicad);
    let mut newer = file.clone();
    newer[16] += 1;
    let longer = [file.as_slice(), b"x"].concat();
    let cases: [(&str, Vec<u8>, &str); 5] = [
        ("empty", Vec::new(), DAMAGED),
        ("text", b"This is no library of parts, but a text of some length.".to_vec(), DAMAGED),
        ("zeros", vec![0; 10_000], DAMAGED),
        ("other format", newer, OTHER),
        ("too long", longer, DAMAGED),
    ];
    for (name, bytes, reason) in cases {
        fs::write(kicad.packed(), bytes).unwrap();
        assert_eq!(search(&open(&kicad.packed())), Err(unavailable(reason)), "{name}");
    }
}

#[test]
#[ignore = "slow"]
fn t_lib_06_a_file_that_is_cut_off_is_unavailable() {
    let kicad = Kicad::new();
    let file = packed(&kicad);
    for length in 0..file.len() {
        fs::write(kicad.packed(), &file[..length]).unwrap();
        assert_eq!(search(&open(&kicad.packed())), Err(unavailable(DAMAGED)), "{length} of {}", file.len());
    }
}

/// Either the file is unavailable, or the change made no difference, as in the few bits that fill up the last byte of a
/// block.
#[test]
#[ignore = "slow"]
fn t_lib_06_a_changed_byte_never_changes_a_part() {
    let kicad = Kicad::new();
    let file = packed(&kicad);
    let read = || {
        let library = open(&kicad.packed());
        let symbol = library.symbol(&LibraryRef::new("Device", "R"))?;
        let footprint = library.footprint(&LibraryRef::new("Pack", "SO-8"))?;
        Ok((symbol.description, symbol.units, footprint.description, footprint.pads))
    };
    fs::write(kicad.packed(), &file).unwrap();
    let original = read().unwrap();
    let mut unnoticed = 0;
    for at in 0..file.len() {
        for change in [0x01, 0x80, 0xff] {
            let mut damaged = file.clone();
            damaged[at] ^= change;
            fs::write(kicad.packed(), damaged).unwrap();
            match read() {
                Ok(parts) => {
                    assert_eq!(parts, original, "byte {at}");
                    unnoticed += 1;
                }
                Err(LibraryError::Unavailable { .. }) => {}
                Err(error) => panic!("byte {at}: {error}"),
            }
        }
    }
    assert!(unnoticed < 10, "{unnoticed}");
}

#[test]
fn t_lib_06_a_file_that_was_repaired_is_used_again() {
    let kicad = Kicad::new();
    // So that the footprint lies in another block than the resistor.
    kicad.write("symbols/Many.kicad_sym", &symbols_file(&many_symbols()));
    let file = packed(&kicad);
    let mut damaged = file.clone();
    *damaged.last_mut().unwrap() ^= 1;
    fs::write(kicad.packed(), damaged).unwrap();
    let library = open(&kicad.packed());
    // The last bytes belong to the footprints. Everything else can still be used.
    assert_eq!(find(&library, PartKind::Footprint, "so-8", 0).total, 1);
    let name = LibraryRef::new("Pack", "SO-8");
    assert_eq!(library.footprint(&name), Err(unavailable(DAMAGED)));
    assert_eq!(library.symbol(&LibraryRef::new("Device", "R")).unwrap().name, "R");
    fs::write(kicad.packed(), file).unwrap();
    assert_eq!(library.footprint(&name).unwrap().name, "SO-8");
}
