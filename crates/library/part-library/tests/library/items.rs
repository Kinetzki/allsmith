//! Single symbols and footprints out of the packed library.

use std::thread;

use allsmith_electronics_model::{Length, LibraryRef, Pin, PinKind, PinShape, Point, Symbol, Turn};
use allsmith_part_library::{LibraryError, PartLibrary, PartSource};

use crate::support::{Kicad, MANY, footprint, many_symbols, symbols_file};

/// One symbol and two that are derived from it. By their names, many others lie between them.
fn library(kicad: &Kicad) -> PartLibrary {
    let amplifier = r#"(symbol "Original" (property "Value" "Original")
        (symbol "Original_1_1"
            (pin input line (at -7.62 2.54 0) (length 2.54) (name "+") (number "3"))
            (pin output line (at 7.62 0 180) (length 2.54) (name "OUT") (number "1")))
        (symbol "Original_2_1"
            (pin power_in line (at 0 7.62 270) (length 3.81) (name "V+") (number "8"))))"#;
    let derived = r#"(symbol "Aaa" (extends "Zzz") (property "Value" "Aaa"))"#;
    let middle = r#"(symbol "Zzz" (extends "Original") (property "Value" "Zzz"))"#;
    kicad.write("symbols/Amp.kicad_sym", &symbols_file(&[derived, &many_symbols(), middle, amplifier].concat()));
    kicad.write("footprints/Pack.pretty/SO-8.kicad_mod", &footprint("SO-8", "Eight legs", &["1", "2", ""]));
    kicad.library()
}

fn name(name: &str) -> LibraryRef {
    name.parse().unwrap()
}

fn amplifier_pins() -> Vec<Vec<Pin>> {
    let pin = |number: &str, name: &str, kind: PinKind, at: Point, turn: Turn, length: i64| Pin {
        number: number.to_owned(),
        name: name.to_owned(),
        kind,
        shape: PinShape::Line,
        at,
        turn,
        length: Length::from_um(length),
        hidden: false,
    };
    vec![
        vec![
            pin("3", "+", PinKind::Input, Point::um(-7620, 2540), Turn::None, 2540),
            pin("1", "OUT", PinKind::Output, Point::um(7620, 0), Turn::Half, 2540),
        ],
        vec![pin("8", "V+", PinKind::PowerInput, Point::um(0, 7620), Turn::ThreeQuarters, 3810)],
    ]
}

fn pins(symbol: Symbol) -> Vec<Vec<Pin>> {
    symbol.units.into_iter().map(|unit| unit.pins).collect()
}

#[test]
fn t_lib_02_a_symbol_has_all_pins_also_when_it_is_derived() {
    let kicad = Kicad::new();
    let library = library(&kicad);
    for own_name in ["Original", "Zzz", "Aaa"] {
        let reference = LibraryRef::new("Amp", own_name);
        let symbol = library.symbol(&reference).unwrap();
        assert_eq!((symbol.name.as_str(), symbol.value.as_str()), (own_name, own_name));
        assert_eq!(symbol.source, Some(reference));
        assert_eq!(pins(symbol), amplifier_pins(), "{own_name}");
    }
}

#[test]
fn t_lib_02_a_footprint_has_all_pads() {
    let kicad = Kicad::new();
    let footprint = library(&kicad).footprint(&name("Pack:SO-8")).unwrap();
    assert_eq!((footprint.name.as_str(), footprint.source), ("SO-8", Some(name("Pack:SO-8"))));
    let pads: Vec<_> = footprint.pads.iter().map(|pad| (pad.number.as_str(), pad.at)).collect();
    assert_eq!(pads, [("1", Point::um(1000, -2000)), ("2", Point::um(1000, -2000)), ("", Point::um(1000, -2000))]);
}

#[test]
fn every_part_is_found_in_a_library_of_many_blocks() {
    let kicad = Kicad::new();
    let library = library(&kicad);
    thread::scope(|scope| {
        for start in 0..4 {
            let library = &library;
            scope.spawn(move || {
                for number in (start..MANY).step_by(4) {
                    let symbol = library.symbol(&LibraryRef::new("Amp", format!("S{number:03}"))).unwrap();
                    let numbers: Vec<String> = symbol.pins().map(|pin| pin.number.clone()).collect();
                    assert_eq!(numbers, ["1".to_owned(), number.to_string()]);
                }
            });
        }
    });
}

#[test]
fn a_part_that_is_not_there_is_not_found() {
    let kicad = Kicad::new();
    let library = library(&kicad);
    for missing in ["Amp:original", "Amp:SO-8", "Other:Original", "Pack:SO-8"] {
        let name = name(missing);
        assert_eq!(library.symbol(&name), Err(LibraryError::NotFound { kind: "symbol", name }));
    }
    let name = name("Amp:Original");
    assert_eq!(library.footprint(&name), Err(LibraryError::NotFound { kind: "footprint", name }));
}
