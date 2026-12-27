//! T-KICAD-06: a schematic that is not right is refused, with the place of the mistake or the version that wrote it.

use std::time::{Duration, Instant};

use allsmith_kicad_format::{KicadError, MAX_BYTES};

use super::support::{Files, file, read};

const HEAD: &str = "(kicad_sch (version 20260306)";
const FIRST: &str = "small.kicad_sch";

fn unreadable(file: &str, line: u32, reason: &str) -> KicadError {
    KicadError::Unreadable { file: file.to_owned(), line, reason: reason.to_owned() }
}

fn version(found: &str) -> KicadError {
    KicadError::Version { file: FIRST.to_owned(), found: found.to_owned() }
}

fn error(text: String) -> Option<KicadError> {
    read(&Files::from([(FIRST.to_owned(), text)])).err()
}

/// A sheet with the file `{file}.kicad_sch`.
fn within(name: &str, file: &str) -> String {
    format!(
        "(sheet (at 10 10) (size 10 10) (uuid \"{name}\") (property \"Sheetname\" \"{name}\" (at 0 0 0)) \
         (property \"Sheetfile\" \"{file}.kicad_sch\" (at 0 0 0)))"
    )
}

/// `sheets` is the name of each file and what is in it.
fn error_in(sheets: &[(&str, String)]) -> Option<KicadError> {
    let files = sheets.iter().map(|(name, contents)| (format!("{name}.kicad_sch"), file(contents)));
    read(&files.collect()).err()
}

#[test]
fn t_kicad_06_a_schematic_that_is_not_right_is_refused() {
    let deep = "(".repeat(100_000);
    let cases = [
        (format!("{HEAD}\n(paper \"A4\")\n"), unreadable(FIRST, 3, "it ends before its last bracket is closed")),
        (format!("{HEAD}\n(text \"x"), unreadable(FIRST, 2, "a text is not closed on its line")),
        (format!("{HEAD}\n{deep}"), unreadable(FIRST, 2, "its brackets are more than 100 deep")),
        (format!("{HEAD})\n(wire))"), unreadable(FIRST, 2, "it goes on after its last bracket is closed")),
        (" ".repeat(MAX_BYTES + 1), unreadable(FIRST, 1, "it is larger than 200 MB")),
        ("(kicad_sch (version 20230121) (generator eeschema) (paper))".into(), version("7 or older, format 20230121")),
        ("(kicad_sch (version 20990101) (paper))".into(), version("newer than 10, format 20990101")),
        (
            "(kicad_sch (version 20990101) (generator_version \"99.0\") (paper))".into(),
            version("99.0, format 20990101"),
        ),
        ("(kicad_sch (paper))".into(), version("7 or older")),
        ("(kicad_sch)".into(), version("7 or older")),
        ("EESchema Schematic File Version 4\nEELAYER 30 0\n".into(), version("5 or older")),
        (String::new(), unreadable(FIRST, 1, "this is not a schematic of KiCad")),
        ("PCBNEW-BOARD Version 1".into(), unreadable(FIRST, 1, "this is not a schematic of KiCad")),
        ("(kicad_pcb (version 20260206))".into(), unreadable(FIRST, 1, "this is not a schematic of KiCad")),
    ];
    for (text, expected) in cases {
        let start: String = text.chars().take(80).collect();
        assert_eq!(error(text), Some(expected), "{start}");
    }
}

#[test]
fn t_kicad_06_a_mistake_in_a_schematic_is_named_with_its_line() {
    let symbol = |more: &str| format!("(symbol (lib_id \"Test:R\")\n{more})");
    let sheet = |more: &str| format!("(sheet (at 0 0) (size 10 10)\n{more})");
    let first = [
        ("(uuid (x))", "something is missing in `uuid`"),
        ("(paper \"A9\")", "`A9` is no paper that KiCad knows"),
        ("(paper \"User\" 100 wide)", "`wide` is not a number"),
        ("(lib_symbols (footprint \"R\"))", "`footprint` is no symbol"),
        ("(wire (pts (xy 1 1)))", "a line has to have two ends"),
        ("(wire (pts (xy 1 1) (xy 2 2) (xy 3 3)))", "a line has to have two ends and nothing between them"),
        ("(wire (pts (arc 1 1) (xy 2 2)))", "a line has to have two ends and nothing between them"),
        ("(wire (uuid \"1\"))", "a wire has no ends"),
        ("(bus (uuid \"1\"))", "a bus has no ends"),
        ("(junction (at 1 x))", "`x` is not a number"),
        ("(no_connect (at 1))", "something is missing in `at`"),
        ("(label)", "something is missing in `label`"),
        ("(label \"A\" (at 1 1 up))", "`up` is not a number"),
        ("(global_label \"A\" (shape round) (at 1 1 0))", "`round` is no direction of a label"),
        ("(text \"x\" (at 1 1 0) (effects (hide maybe)))", "`maybe` is neither yes nor no"),
        ("(text_box \"x\" (at 1 1 0))", "a text box has no size"),
        ("(symbol (at 1 1 0))", "a symbol does not say from which library it is"),
        ("(sheet (property \"Sheetname\" \"A\"))", "a sheet has no name or no file"),
        ("(sheet (property \"Sheetfile\" \"a.kicad_sch\"))", "a sheet has no name or no file"),
    ];
    let second = [
        (symbol("(at 1 1 45)"), "the angle has to be 0, 90, 180 or 270"),
        (symbol("(mirror z)"), "a symbol can be mirrored at x or y alone"),
        (symbol("(unit B)"), "`B` is not a count"),
        (symbol("(unit -1)"), "`-1` is not a count"),
        (symbol("(dnp maybe)"), "`maybe` is neither yes nor no"),
        (symbol("(property \"\" \"x\")"), "a property has no name"),
        (symbol("(instances (path \"/\"))"), "only projects can stand in `instances`"),
        (
            symbol("(instances (project \"small\" (reference \"R1\")))"),
            "only paths can stand in a project of `instances`",
        ),
        (sheet("(pin \"A\" sideways (at 0 0 0))"), "`sideways` is no direction of a label"),
        (sheet("(pin \"A\" input (at 0 0 45))"), "the angle has to be 0, 90, 180 or 270"),
    ];
    for (contents, reason) in first {
        let found = error(file(&format!("\n{contents}")));
        assert_eq!(found, Some(unreadable(FIRST, 3, reason)), "{contents}");
    }
    for (contents, reason) in second {
        assert_eq!(error(file(&contents)), Some(unreadable(FIRST, 3, reason)), "{contents}");
    }
}

/// The copy is read on its own, so its lines have to be counted on.
#[test]
fn t_kicad_06_a_mistake_in_the_copy_of_a_symbol_is_named_with_its_line() {
    let copy = "(lib_symbols (symbol \"Test:New\" (symbol \"New_1_1\"\n(pin passive line (at x 0 0)))))\n\
                (symbol (lib_id \"Test:New\") (at 0 0 0))";
    assert_eq!(error(file(copy)), Some(unreadable(FIRST, 3, "`x` is not a number")));
    let turned = copy.replace("(at 0 0 0))", "(at 0 0 0) (body_style 2))").replace("New_1_1", "New_1_2");
    assert_eq!(error(file(&turned)), Some(unreadable(FIRST, 3, "`x` is not a number")));
}

#[test]
fn t_kicad_06_a_sheet_inside_of_itself_is_refused() {
    let reason = "this sheet is inside of itself";
    let alone = [("small", format!("\n{}", within("A", "small")))];
    assert_eq!(error_in(&alone), Some(unreadable(FIRST, 3, reason)));
    let in_turn = [("small", within("A", "a")), ("a", within("B", "b")), ("b", format!("\n\n{}", within("A", "a")))];
    assert_eq!(error_in(&in_turn), Some(unreadable("b.kicad_sch", 4, reason)));
}

#[test]
fn t_kicad_06_a_schematic_has_at_most_200_pages() {
    // KiCad goes through them from left to right.
    let one = |file: &str, number: usize| {
        within(&format!("{file}{number}"), file).replace("(at 10 10)", &format!("(at {number} 10)")) + "\n"
    };
    let many = |file: &str, count: usize| (0..count).map(|number| one(file, number)).collect::<String>();
    let last = || ("last", String::new());
    assert_eq!(error_in(&[("small", many("last", 199)), last()]), None);
    let reason = "with this sheet, the schematic has more than 200 pages";
    assert_eq!(error_in(&[("small", many("last", 200)), last()]), Some(unreadable(FIRST, 201, reason)));

    // Six files, whose sheets come to 10,000 million.
    let hostile = [
        ("small", many("a", 100)),
        ("a", many("b", 100)),
        ("b", many("c", 100)),
        ("c", many("d", 100)),
        ("d", many("last", 100)),
        last(),
    ];
    let start = Instant::now();
    let found = error_in(&hostile);
    assert!(matches!(&found, Some(KicadError::Unreadable { reason: found, .. }) if found == reason), "{found:?}");
    assert!(start.elapsed() < Duration::from_secs(1), "{:?}", start.elapsed());
}

#[test]
#[ignore = "slow"]
fn t_kicad_06_small_files_cannot_ask_for_endless_buses() {
    let reason = "with this one, the buses of the schematic hold more than 1000000 nets";
    let label = |name: &str| format!("(label \"{name}\" (at 10 10 0))");
    let alias = format!("(bus_alias \"A\" (members {}))", "\"N\" ".repeat(1_000));
    let cases = [
        (format!("\n{}", label("D[0..999999999]")), Some(unreadable(FIRST, 3, reason))),
        (format!("\n{}", label("D[0..18446744073709551615]")), None),
        (format!("\n{}", label("{D[0..999999] E[0..999999]}")), Some(unreadable(FIRST, 3, reason))),
        (
            (0..3).map(|number| label(&format!("D{number}[0..399999]")) + "\n").collect(),
            Some(unreadable(FIRST, 4, reason)),
        ),
        (format!("{alias}\n{}", label(&format!("{{{}}}", "A ".repeat(1_001)))), Some(unreadable(FIRST, 3, reason))),
    ];
    let start = Instant::now();
    for (contents, expected) in cases {
        let end: String = contents.chars().rev().take(60).collect();
        assert_eq!(error(file(&contents)), expected, "{}", end.chars().rev().collect::<String>());
    }
    assert!(start.elapsed() < Duration::from_secs(10), "{:?}", start.elapsed());
}

/// A text that stands for itself several times, and files that are used again and again.
#[test]
#[ignore = "slow"]
fn t_kicad_06_texts_that_multiply_come_to_an_end() {
    let long = "${SHEETNAME}".repeat(500);
    let first: String = (0..150).map(|number| within(&format!("S{number}"), "a") + "\n").collect();
    let first = first.replace("\"Sheetname\" \"S1\"", &format!("\"Sheetname\" \"{long}\""));
    let texts = format!("(text \"{long}\" (at 10 10 0))\n").repeat(100);
    let start = Instant::now();
    assert_eq!(error_in(&[("small", first), ("a", texts)]), None);
    // It takes 7 s alone, and three times as long beside all the others.
    assert!(start.elapsed() < Duration::from_secs(60), "{:?}", start.elapsed());
}

fn sample() -> [(&'static str, &'static str); 2] {
    [
        (FIRST, include_str!("files/kicad8/small.kicad_sch").trim_end()),
        ("stage.kicad_sch", include_str!("files/kicad8/stage.kicad_sch").trim_end()),
    ]
}

/// The sample with one of its files exchanged.
fn with(name: &str, text: String) -> Files {
    let mut files: Files = sample().into_iter().map(|(file, text)| (file.to_owned(), text.to_owned())).collect();
    files.insert(name.to_owned(), text);
    files
}

#[test]
fn t_kicad_06_a_schematic_can_be_cut_off_anywhere() {
    let (name, text) = sample()[1];
    for end in (0..text.len()).step_by(31) {
        assert!(read(&with(name, text[..end].to_owned())).is_err(), "{end}");
    }
}

/// Whatever comes out, it has to come out.
#[test]
#[ignore = "slow"]
fn t_kicad_06_a_single_wrong_sign_in_a_schematic_is_no_danger() {
    let (name, text) = sample()[1];
    let signs = ["(", ")", "\"", "-", "9", "\\", "\n"];
    for (at, sign) in (0..text.len()).step_by(17).zip(signs.into_iter().cycle()) {
        let _ = read(&with(name, [&text[..at], sign, &text[at + 1..]].concat()));
    }
}

/// Each word in turn is replaced by something that does not belong there.
#[test]
fn t_kicad_06_a_single_wrong_word_in_a_schematic_is_no_danger() {
    let words = ["-1", "0", "99999999999", "1e300", "NaN", "\"\"", "\"${A}\"", "\"X[0..9]\"", "()", "yes"];
    let (name, text) = sample()[1];
    let places = text.match_indices(' ').map(|(at, _)| at + 1);
    for (start, word) in places.step_by(3).zip(words.into_iter().cycle()) {
        let end = text[start..].find([' ', ')', '\n']).map_or(text.len(), |length| start + length);
        let _ = read(&with(name, [&text[..start], word, &text[end..]].concat()));
    }
}
