//! How KiCad's folders become one file.

use std::{fs, process::Command};

use allsmith_part_library::PartKind;

use crate::support::{Kicad, find, footprint, many_symbols, names, open, symbols_file};

const ORIGINAL: &str =
    "(symbol \"B\" (symbol \"B_1_1\" (pin input line (at 0 0 0) (length 1) (name \"\") (number \"1\"))))";
const DERIVED: &str = "(symbol \"A\" (extends \"B\") (property \"Value\" \"A\"))";

fn with_footprint() -> Kicad {
    let kicad = Kicad::new();
    kicad.write("footprints/Pack.pretty/F.kicad_mod", &footprint("F", "", &["1"]));
    kicad
}

#[test]
fn a_library_can_be_one_file_or_a_folder_with_a_file_for_each_symbol() {
    let (one, many) = (with_footprint(), with_footprint());
    one.write("symbols/Lib.kicad_sym", &symbols_file(&format!("{ORIGINAL} {DERIVED}")));
    many.write("symbols/Lib.kicad_symdir/B.kicad_sym", &symbols_file(ORIGINAL));
    many.write("symbols/Lib.kicad_symdir/A.kicad_sym", &symbols_file(DERIVED));
    let (one, many) = (one.pack().unwrap(), many.pack().unwrap());
    assert_eq!((one.libraries, one.symbols, one.footprints), (2, 2, 1));
    assert_eq!((many.libraries, many.symbols, many.footprints), (2, 2, 1));
    assert!(one.file == many.file);
}

#[test]
fn the_same_input_makes_the_same_file() {
    let kicad = with_footprint();
    kicad.write("symbols/Many.kicad_sym", &symbols_file(&many_symbols()));
    let (first, second) = (kicad.pack().unwrap(), kicad.pack().unwrap());
    assert!(first.file == second.file);
    // Almost half a megabyte of text that says the same again and again.
    assert!(first.file.len() < 50_000, "{}", first.file.len());
}

#[test]
fn other_files_beside_the_libraries_are_passed_over() {
    let kicad = with_footprint();
    kicad.write("symbols/Lib.kicad_symdir/B.kicad_sym", &symbols_file(ORIGINAL));
    kicad.write("symbols/README.md", "Symbols");
    kicad.write("symbols/tools/check.kicad_sym", "no library");
    kicad.write("footprints/Pack.pretty/notes.txt", "no footprint");
    let packing = kicad.pack().unwrap();
    assert_eq!((packing.libraries, packing.symbols, packing.footprints), (2, 1, 1));
}

#[test]
fn everything_that_cannot_be_read_is_listed() {
    let kicad = with_footprint();
    kicad.write("symbols/Good.kicad_sym", &symbols_file(ORIGINAL));
    kicad.write("symbols/Bad.kicad_symdir/X.kicad_sym", &symbols_file("\n(symbol \"X\" (extends \"Y\"))"));
    kicad.write("symbols/Bad.kicad_symdir/Z.kicad_sym", "(kicad_symbol_lib (version 20220914))");
    kicad.write("footprints/Pack.pretty/Broken.kicad_mod", "(footprint \"Broken\" (version 20260206)");
    kicad.write("footprints/Pack.pretty/Renamed.kicad_mod", &footprint("Other", "", &[]));
    let problems = kicad.pack().unwrap_err().to_string();
    let lines: Vec<&str> = problems.lines().collect();
    let expected = [
        ("X.kicad_sym", "line 3: symbol `X`: `Y`, which it is derived from, is missing or broken"),
        ("Z.kicad_sym", "was written by another version of KiCad (7 or older, format 20220914)"),
        ("Broken.kicad_mod", "line 1: it ends before its last bracket is closed"),
        ("Renamed.kicad_mod", "the footprint in it is called `Other`"),
    ];
    assert_eq!(lines.len(), expected.len(), "{problems}");
    for (line, (file, reason)) in lines.iter().zip(expected) {
        assert!(line.contains(file) && line.contains(reason), "{line}");
    }
}

#[test]
fn a_name_can_stand_for_one_thing_only() {
    let kicad = with_footprint();
    kicad.write("symbols/Lib.kicad_symdir/B.kicad_sym", &symbols_file(ORIGINAL));
    kicad.write("symbols/Lib.kicad_symdir/C.kicad_sym", &symbols_file(ORIGINAL));
    assert_eq!(kicad.pack().unwrap_err().to_string(), "Lib: there are two items called `B`");
    let kicad = with_footprint();
    kicad.write("symbols/Lib.kicad_symdir/B.kicad_sym", &symbols_file(ORIGINAL));
    kicad.write("symbols/Lib.kicad_sym", &symbols_file(ORIGINAL));
    assert_eq!(kicad.pack().unwrap_err().to_string(), "there are two libraries called `Lib`");
}

#[test]
fn folders_without_parts_are_a_mistake() {
    let kicad = Kicad::new();
    let problems = kicad.pack().unwrap_err().to_string();
    let lines: Vec<&str> = problems.lines().collect();
    assert!(lines[0].ends_with("symbols: there are no symbols"), "{problems}");
    assert!(lines[1].ends_with("footprints: there are no footprints"), "{problems}");
}

#[test]
fn the_tool_writes_the_file_or_says_what_is_wrong() {
    let run = |kicad: &Kicad| {
        let mut tool = Command::new(env!("CARGO_BIN_EXE_pack-library"));
        tool.args([kicad.symbols(), kicad.footprints(), kicad.packed()]).output().unwrap()
    };
    let kicad = with_footprint();
    kicad.write("symbols/Lib.kicad_sym", &symbols_file(ORIGINAL));
    let done = run(&kicad);
    assert!(done.status.success(), "{done:?}");
    let report = String::from_utf8(done.stdout).unwrap();
    assert!(report.starts_with("1 symbols and 1 footprints from 2 libraries in "), "{report}");
    assert_eq!(names(&find(&open(&kicad.packed()), PartKind::Symbol, "b", 0)), ["Lib:B"]);
    fs::remove_file(kicad.packed()).unwrap();
    kicad.write("symbols/Bad.kicad_sym", "no library");
    let failed = run(&kicad);
    assert_eq!(failed.status.code(), Some(1));
    let report = String::from_utf8(failed.stderr).unwrap();
    assert!(report.contains("Bad.kicad_sym cannot be read: line 1: this is not a symbol library of KiCad"), "{report}");
    assert!(!kicad.packed().exists());
    let unused = Command::new(env!("CARGO_BIN_EXE_pack-library")).output().unwrap();
    assert_eq!(unused.status.code(), Some(2));
}
