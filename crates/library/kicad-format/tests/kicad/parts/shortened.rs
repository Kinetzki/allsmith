//! Files that are kept in a packed library: one part each, with nothing in them that is not needed.

use allsmith_electronics_model::{Footprint, Symbol};
use allsmith_kicad_format::{Source, SymbolFile, read_footprint, read_symbol_files, shorten_footprint, split_symbols};

use crate::parts::support::{AMPLIFIERS, PLUG, source, symbols_in};

#[test]
fn a_shortened_footprint_has_no_more_blanks_than_it_needs() {
    let file = r#"(footprint "A (b)"
        (version 20260206) (generator "pcbnew") (generator_version "10.0")
        # A note
        (descr "two  words, \"quoted\"")
        (attr smd exclude_from_bom)
        (uuid "00000000-0000-4000-8000-000000000001")
        (pad "" smd rect (at 1 -2) (size 1 1) (layers "F.Cu" "F.Mask") (tstamp 1)))"#;
    let short = r#"(footprint "A (b)"(version 20260206)(descr "two  words, \"quoted\"")(attr smd exclude_from_bom)(pad "" smd rect(at 1 -2)(size 1 1)(layers "F.Cu" "F.Mask")))"#;
    assert_eq!(shorten_footprint(source(file)).unwrap(), short);
}

#[test]
fn a_shortened_footprint_reads_the_same() {
    let original = read_footprint(source(PLUG)).unwrap();
    let text = shorten_footprint(source(PLUG)).unwrap();
    let short = read_footprint(source(&text)).unwrap();
    assert!(text.len() < PLUG.len());
    assert_eq!(Footprint { id: original.item.part.id, ..short.item.part }, original.item.part);
    assert_eq!(short.item.keywords, original.item.keywords);
}

#[test]
fn every_symbol_of_a_library_gets_a_file_that_reads_the_same() {
    let files = split_symbols(source(AMPLIFIERS)).unwrap();
    let names: Vec<_> = files.iter().map(|file| (file.name.as_str(), file.parent.as_deref())).collect();
    assert_eq!(names, [("Dual", None), ("Fast", Some("Dual"))]);
    let sources: Vec<Source<'_>> = files.iter().map(|file| source(&file.text)).collect();
    let again = read_symbol_files(&sources).into_iter().map(|symbol| symbol.unwrap().item);
    for (original, short) in symbols_in(AMPLIFIERS).into_iter().zip(again) {
        assert_eq!(Symbol { id: original.item.part.id, ..short.part }, original.item.part);
        assert_eq!(short.keywords, original.item.keywords);
    }
}

#[test]
fn the_format_of_a_symbol_stays_known() {
    let library = "(kicad_symbol_lib (version 20231120) (generator \"x\") (symbol \"A\" (property \"Value\" \"~\")))";
    let file = SymbolFile {
        name: "A".to_owned(),
        parent: None,
        text: "(kicad_symbol_lib(version 20231120)(symbol \"A\"(property \"Value\" \"~\")))".to_owned(),
    };
    assert_eq!(split_symbols(source(library)).unwrap(), [file]);
}
