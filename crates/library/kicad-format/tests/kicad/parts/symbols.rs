use allsmith_electronics_model::{
    Angle, Horizontal, Length, LibraryRef, Pin, PinKind, PinLabels, PinShape, Point, Shape, Size, Symbol,
    SymbolDrawing, SymbolFill, SymbolKind, TextPlace, TextStyle, Turn, Vertical,
};
use allsmith_kicad_format::{Source, read_symbol_files, read_symbols};

use crate::parts::support::{AMPLIFIERS, SWITCH_OF_KICAD_8, symbol, symbols_in};

const INCH_TENTH: Length = Length::from_um(2540);

fn pin(number: &str, name: &str, kind: PinKind, at: Point, turn: Turn) -> Pin {
    let (number, name) = (number.to_owned(), name.to_owned());
    Pin { number, name, kind, shape: PinShape::Line, at, turn, length: INCH_TENTH, hidden: false }
}

fn amplifier_pins() -> Vec<Pin> {
    vec![
        pin("3", "+", PinKind::Input, Point::um(-7620, 2540), Turn::None),
        Pin { shape: PinShape::Inverted, ..pin("2", "~{IN}/2", PinKind::Input, Point::um(-7620, -2540), Turn::None) },
        pin("1", "", PinKind::Output, Point::um(7620, 0), Turn::Half),
    ]
}

fn supply_pins() -> Vec<Pin> {
    let length = Length::from_um(3810);
    vec![
        Pin { length, ..pin("8", "V+", PinKind::PowerInput, Point::um(-2540, 7620), Turn::ThreeQuarters) },
        Pin { length, hidden: true, ..pin("4", "V-", PinKind::PowerInput, Point::um(-2540, -7620), Turn::Quarter) },
    ]
}

fn pins(symbol: &Symbol) -> Vec<Vec<Pin>> {
    symbol.units.iter().map(|unit| unit.pins.clone()).collect()
}

#[test]
fn a_symbol_has_everything_that_its_file_says() {
    let symbol = symbols_in(AMPLIFIERS).remove(0).item.part;
    assert_eq!(symbol.name, "Dual");
    assert_eq!(symbol.source, None);
    assert_eq!(symbol.kind, SymbolKind::Part);
    assert_eq!(symbol.prefix, "U");
    assert_eq!(symbol.value, "Dual");
    assert_eq!(symbol.description, "Two amplifiers, 1/2 watt");
    assert_eq!(symbol.datasheet, "https://example.org/dual.pdf");
    assert_eq!(symbol.footprint, Some(LibraryRef::new("Package_SO", "SO-8")));
    assert_eq!(symbol.pin_labels, PinLabels { numbers: true, names: true, name_offset: Length::from_um(127) });
    let pen = Length::from_nm(152_400);
    let style = TextStyle { horizontal: Horizontal::Left, ..TextStyle::plain(Length::from_um(1270), pen) };
    let reference = TextPlace { at: Point::um(0, 5080), angle: Angle::ZERO, style, hidden: false };
    assert_eq!(symbol.reference_text, reference);
    let style = TextStyle {
        horizontal: Horizontal::Right,
        vertical: Vertical::Bottom,
        ..TextStyle::plain(Length::from_um(1000), Length::from_um(200))
    };
    let angle = Angle::from_degrees(90);
    assert_eq!(symbol.value_text, TextPlace { at: Point::um(0, -5080), angle, style, hidden: false });
}

#[test]
fn every_unit_has_the_drawings_that_all_have_in_common() {
    let symbol = symbols_in(AMPLIFIERS).remove(0).item.part;
    let circle = SymbolDrawing {
        shape: Shape::Circle { center: Point::ORIGIN, radius: Length::from_um(1000) },
        width: Length::from_nm(152_400),
        fill: SymbolFill::None,
    };
    let triangle = SymbolDrawing {
        shape: Shape::Polygon { points: vec![Point::um(-5080, 5080), Point::um(5080, 0), Point::um(-5080, -5080)] },
        width: Length::from_um(254),
        fill: SymbolFill::Body,
    };
    let drawings: Vec<_> = symbol.units.iter().map(|unit| unit.drawings.clone()).collect();
    assert_eq!(drawings, [vec![circle.clone(), triangle], vec![circle]]);
    let names: Vec<&str> = symbol.units.iter().map(|unit| unit.name.as_str()).collect();
    assert_eq!(names, ["", "Supply"]);
    assert_eq!(pins(&symbol), [amplifier_pins(), supply_pins()]);
}

#[test]
fn a_derived_symbol_takes_over_what_it_does_not_say_itself() {
    let mut symbols = symbols_in(AMPLIFIERS);
    let (fast, dual) = (symbols.remove(1).item, symbols.remove(0).item);
    assert_eq!(fast.keywords, "opamp amplifier");
    let expected = Symbol {
        id: fast.part.id,
        name: "Fast".to_owned(),
        value: "Fast".to_owned(),
        description: "Two fast amplifiers".to_owned(),
        reference_text: fast.part.reference_text,
        value_text: fast.part.value_text,
        ..dual.part
    };
    assert_eq!(fast.part, expected);
    assert_eq!(fast.part.reference_text.at, Point::um(1270, 6350));
    assert_eq!(pins(&fast.part), [amplifier_pins(), supply_pins()]);
}

#[test]
fn a_derived_symbol_can_stand_in_a_file_of_its_own_and_before_its_original() {
    let file =
        |name: &str, contents: &str| format!("(kicad_symbol_lib (version 20251024) (symbol \"{name}\" {contents}))");
    let youngest = file("C", "(extends \"B\") (property \"Value\" \"c\")");
    let middle = file("B", "(extends \"A\") (property \"Value\" \"b\") (property \"Description\" \"of b\")");
    let original =
        file("A", "(symbol \"A_1_1\" (pin input line (at 0 0 0) (length 2.54) (name \"X\") (number \"1\")))");
    let sources = [&youngest, &middle, &original].map(|text| Source { file: "file", text });
    let symbols: Vec<Symbol> =
        read_symbol_files(&sources).into_iter().map(|symbol| symbol.unwrap().item.part).collect();
    let texts: Vec<_> = symbols.iter().map(|symbol| [&*symbol.name, &symbol.value, &symbol.description]).collect();
    assert_eq!(texts, [["C", "c", "of b"], ["B", "b", "of b"], ["A", "", ""]]);
    for symbol in symbols {
        assert_eq!(pins(&symbol), [[pin("1", "X", PinKind::Input, Point::ORIGIN, Turn::None)]]);
    }
}

#[test]
fn a_symbol_without_its_original_does_not_keep_the_others_back() {
    let cases = [
        ("(symbol \"B\" (extends \"A\"))", "symbol `B`: `A`, which it is derived from, is missing or broken"),
        ("(symbol \"B\" (extends \"B\"))", "symbol `B`: it is derived in a circle, or over too many others"),
    ];
    for (broken, reason) in cases {
        let text = format!("(kicad_symbol_lib (version 20251024)\n{broken}\n(symbol \"C\"))");
        let symbols = read_symbols(Source { file: "file", text: &text }).unwrap();
        let [Err(error), Ok(good)] = symbols.as_slice() else { panic!("{symbols:?}") };
        assert_eq!(error.to_string(), format!("file cannot be read: line 2: {reason}"));
        assert_eq!(good.item.part.name, "C");
    }
}

#[test]
fn files_of_kicad_8_say_some_things_in_another_way() {
    let reading = symbols_in(SWITCH_OF_KICAD_8).remove(0);
    let symbol = reading.item.part;
    let name_offset = Length::from_um(1016);
    assert_eq!(symbol.pin_labels, PinLabels { numbers: false, names: false, name_offset });
    assert_eq!(symbol.prefix, "SW");
    assert_eq!(symbol.datasheet, "");
    assert_eq!(symbol.footprint, None);
    assert!(!symbol.reference_text.hidden);
    let left = pin("1", "", PinKind::Passive, Point::um(-5080, 0), Turn::None);
    let right = Pin { hidden: true, ..pin("2", "B", PinKind::Passive, Point::um(5080, 0), Turn::Half) };
    assert_eq!(pins(&symbol), [[left, right]]);
    assert_eq!(reading.left_out, []);
}

#[test]
fn a_supply_symbol_names_its_net_by_its_pin() {
    let symbol = symbol(
        r##"(power global) (property "Reference" "#PWR") (property "Value" "GND")
            (symbol "S_1_1" (pin power_in line (at 0 0 270) (length 0) (name "GND") (number "1")))"##,
    );
    let part = symbol.item.part;
    assert_eq!((part.kind, part.prefix.as_str()), (SymbolKind::Supply, "#PWR"));
    assert_eq!(part.naming_pin().map(|pin| pin.name.as_str()), Some("GND"));
    assert_eq!(symbol.left_out, []);
}

#[test]
fn stacked_numbers_become_single_pins_at_the_same_place() {
    let cases: [(&str, &[&str]); 12] = [
        ("7", &["7"]),
        ("[1-4]", &["1", "2", "3", "4"]),
        ("[1,3]", &["1", "3"]),
        ("[ 2 , 5-6 ]", &["2", "5", "6"]),
        ("[A1-A3,B7]", &["A1", "A2", "A3", "B7"]),
        ("[9-9]", &["9"]),
        ("[1,15,38,39]", &["1", "15", "38", "39"]),
        // What KiCad cannot take apart stays as it is written.
        ("[4-1]", &["[4-1]"]),
        ("[A1-B3]", &["[A1-B3]"]),
        ("[x-y]", &["[x-y]"]),
        ("[]", &["[]"]),
        ("[1", &["[1"]),
    ];
    for (written, expected) in cases {
        let contents = format!(
            r#"(symbol "S_1_1" (pin passive line (at 2.54 -5.08 90) (length 2.54) (name "N") (number "{written}")))"#
        );
        let symbol = symbol(&contents).item.part;
        let place = Point::um(2540, -5080);
        let expected: Vec<Pin> =
            expected.iter().map(|number| pin(number, "N", PinKind::Passive, place, Turn::Quarter)).collect();
        assert_eq!(pins(&symbol), [expected], "{written}");
    }
}

#[test]
fn every_kind_and_shape_of_pin_is_known() {
    let kinds = [
        ("input", PinKind::Input),
        ("output", PinKind::Output),
        ("bidirectional", PinKind::Bidirectional),
        ("tri_state", PinKind::TriState),
        ("passive", PinKind::Passive),
        ("free", PinKind::Free),
        ("unspecified", PinKind::Unspecified),
        ("power_in", PinKind::PowerInput),
        ("power_out", PinKind::PowerOutput),
        ("open_collector", PinKind::OpenCollector),
        ("open_emitter", PinKind::OpenEmitter),
        ("no_connect", PinKind::NotConnected),
    ];
    let shapes = [
        ("line", PinShape::Line),
        ("inverted", PinShape::Inverted),
        ("clock", PinShape::Clock),
        ("inverted_clock", PinShape::InvertedClock),
        ("input_low", PinShape::InputLow),
        ("clock_low", PinShape::ClockLow),
        ("output_low", PinShape::OutputLow),
        ("edge_clock_high", PinShape::EdgeClockHigh),
        ("non_logic", PinShape::NonLogic),
    ];
    let read = |kind: &str, shape: &str| {
        let pin = format!(r#"(symbol "S_1_1" (pin {kind} {shape} (at 0 0 0) (length 0) (name "") (number "1")))"#);
        let pin = symbol(&pin).item.part.units[0].pins[0].clone();
        (pin.kind, pin.shape)
    };
    for (word, kind) in kinds {
        assert_eq!(read(word, "line"), (kind, PinShape::Line));
    }
    for (word, shape) in shapes {
        assert_eq!(read("input", word), (PinKind::Input, shape));
    }
}

#[test]
fn letters_of_another_size_are_kept_for_texts() {
    let symbol =
        symbol(r#"(property "Reference" "R?" (at 0 0 0) (effects (font (size 2 1) (italic yes)) (hide yes)))"#);
    let part = symbol.item.part;
    assert_eq!(part.prefix, "R");
    let style = part.reference_text.style;
    // KiCad names the height first.
    assert_eq!(style.size, Size::new(Length::from_um(1000), Length::from_um(2000)));
    assert!(style.italic && part.reference_text.hidden);
}
