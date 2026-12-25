//! T-KICAD-06: files that are not right are refused, with the place of the mistake or the version that wrote them.

use allsmith_kicad_format::{
    KicadError, MAX_BYTES, Source, read_footprint, read_symbols, shorten_footprint, split_symbols,
};

use crate::parts::support::{AMPLIFIERS, PLUG, source};

fn unreadable(line: u32, reason: &str) -> KicadError {
    KicadError::Unreadable { file: "part".to_owned(), line, reason: reason.to_owned() }
}

fn version(found: &str) -> KicadError {
    KicadError::Version { file: "part".to_owned(), found: found.to_owned() }
}

#[test]
fn t_kicad_06_a_footprint_that_is_not_right_is_refused() {
    let deep = "(".repeat(100_000);
    let large = " ".repeat(MAX_BYTES + 1);
    let head = "(footprint \"F\" (version 20260206)";
    let cases = [
        (format!("{head}\n(descr \"x\")\n"), unreadable(3, "it ends before its last bracket is closed")),
        (format!("{head}\n(descr \"x"), unreadable(2, "a text is not closed on its line")),
        (format!("{head}\n{deep}"), unreadable(2, "its brackets are more than 100 deep")),
        (format!("{head})\n\n(pad \"1\" smd rect))"), unreadable(3, "it goes on after its last bracket is closed")),
        (large, unreadable(1, "it is larger than 200 MB")),
        ("(footprint \"F\" (version 20221018) (layer \"F.Cu\"))".into(), version("7 or older, format 20221018")),
        ("(footprint \"F\" (version 20990101) (layer \"F.Cu\"))".into(), version("newer than 10, format 20990101")),
        (
            "(footprint \"F\" (version 20990101) (generator_version \"99.0\") (layer \"F.Cu\"))".into(),
            version("99.0, format 20990101"),
        ),
        ("(footprint \"F\" (layer \"F.Cu\"))".into(), version("7 or older")),
        ("(module F (layer F.Cu))".into(), version("5 or older")),
        (String::new(), unreadable(1, "this is not a footprint of KiCad")),
        ("# A note\nA text of another kind".into(), unreadable(1, "this is not a footprint of KiCad")),
        ("(kicad_symbol_lib (version 20251024))".into(), unreadable(1, "this is not a footprint of KiCad")),
        (format!("{head}\n(pad \"1\" smd rect\n(size 1 x)))"), unreadable(3, "`x` is not a number")),
        (format!("{head}\n(pad \"1\" smd rect (size 1)))"), unreadable(2, "something is missing in `size`")),
        (format!("{head}\n(pad \"1\" glued rect))"), unreadable(2, "`glued` is no kind of pad")),
        (
            format!("{head}\n(pad \"1\" smd rect (at 5000 0) (size 1 1)))"),
            unreadable(2, "5000 mm is more than the 1000 mm allowed"),
        ),
        (format!("{head}\n(fp_line (start 0 0)))"), unreadable(2, "`fp_line` has no `end`")),
    ];
    for (text, expected) in cases {
        let start: String = text.chars().take(80).collect();
        assert_eq!(read_footprint(source(&text)), Err(expected), "{start}");
    }
}

#[test]
fn t_kicad_06_a_library_of_symbols_that_is_not_right_is_refused() {
    let deep = "(".repeat(100_000);
    let head = "(kicad_symbol_lib (version 20251024)";
    let cases = [
        (format!("{head}\n(symbol \"S\""), unreadable(2, "it ends before its last bracket is closed")),
        (format!("{head}\n(symbol \"S\" {deep}"), unreadable(2, "its brackets are more than 100 deep")),
        (format!("{head}\n(symbol \"S\")))"), unreadable(2, "it goes on after its last bracket is closed")),
        (" ".repeat(MAX_BYTES + 1), unreadable(1, "it is larger than 200 MB")),
        ("(kicad_symbol_lib (version 20220914))".into(), version("7 or older, format 20220914")),
        ("(kicad_symbol_lib (version 20990101))".into(), version("newer than 10, format 20990101")),
        ("EESchema-LIBRARY Version 2.4\n#encoding utf-8\n".into(), version("5 or older")),
        ("(kicad_symbol_lib (version new))".into(), unreadable(1, "its version is not a number")),
        ("{\"kind\": \"json\"}".into(), unreadable(1, "this is not a symbol library of KiCad")),
        (format!("{head}\n(footprint \"F\"))"), unreadable(2, "`footprint` does not belong into a symbol library")),
    ];
    for (text, expected) in cases {
        let start: String = text.chars().take(80).collect();
        assert_eq!(read_symbols(source(&text)), Err(expected), "{start}");
    }
}

#[test]
fn t_kicad_06_a_symbol_that_is_not_right_does_not_keep_the_others_back() {
    let cases = [
        ("(symbol \"X_1_1\")", "`X_1_1` is no unit of `S`"),
        ("(symbol \"S_201_1\")", "it has more than 200 units"),
        ("(symbol \"S_1_1\" (pin input line (length 1)))", "a pin has no place"),
        ("(symbol \"S_1_1\" (pin input line (at 0 0 45)))", "a pin can be turned by 0, 90, 180 or 270 degrees only"),
        (
            "(symbol \"S_1_1\" (pin input line (at 0 0 0) (number \"[1-4000000000]\")))",
            "its curves, letters and pins come to more than 5000000 pieces",
        ),
        ("(in_bom maybe)", "`maybe` is neither yes nor no"),
    ];
    for (contents, reason) in cases {
        let text = format!("(kicad_symbol_lib (version 20251024) (symbol \"S\"\n{contents}) (symbol \"T\"))");
        let symbols = read_symbols(source(&text)).unwrap();
        let [Err(error), Ok(good)] = symbols.as_slice() else { panic!("{contents}: {symbols:?}") };
        assert_eq!(*error, unreadable(2, reason));
        assert_eq!(good.item.part.name, "T");
    }
}

#[test]
fn t_kicad_06_a_file_can_be_cut_off_anywhere() {
    let (plug, amplifiers) = (PLUG.trim_end(), AMPLIFIERS.trim_end());
    for end in (0..plug.len()).step_by(7) {
        assert!(read_footprint(source(&plug[..end])).is_err(), "{end}");
        assert!(shorten_footprint(source(&plug[..end])).is_err(), "{end}");
    }
    for end in (0..amplifiers.len()).step_by(17) {
        assert!(read_symbols(source(&amplifiers[..end])).is_err(), "{end}");
        assert!(split_symbols(source(&amplifiers[..end])).is_err(), "{end}");
    }
}

/// Whatever comes out, it has to come out.
#[test]
fn t_kicad_06_a_single_wrong_sign_is_no_danger() {
    for at in (0..PLUG.len()).step_by(3) {
        for sign in ["(", ")", "\"", "-", "9", "\\", "\n"] {
            let text = [&PLUG[..at], sign, &PLUG[at + 1..]].concat();
            let _ = read_footprint(Source { file: "part", text: &text });
        }
    }
}

#[test]
fn t_kicad_06_symbols_derived_from_each_other_cannot_take_up_all_memory() {
    let unit = |number: usize| format!("(symbol \"A_{number}_1\")");
    let units: String = (1..=200).map(unit).collect();
    // Every unit repeats what all have in common, and so does every derived symbol.
    let common = "(circle (center 0 0) (radius 1))".repeat(10_000);
    let original = format!("(symbol \"A\" (symbol \"A_0_1\" {common}) {units})");
    let derived: String = (0..100).map(|number| format!("(symbol \"B{number}\" (extends \"A\"))")).collect();
    let text = format!("(kicad_symbol_lib (version 20251024) {original} {derived})");
    let symbols = read_symbols(source(&text)).unwrap();
    let refused = symbols.iter().filter_map(|symbol| symbol.as_ref().err()).map(ToString::to_string);
    let refused: Vec<String> = refused.collect();
    assert!((1..=100).contains(&refused.len()), "{}", refused.len());
    for reason in refused {
        assert!(reason.ends_with("the symbols of this library take up too much memory"), "{reason}");
    }
}
