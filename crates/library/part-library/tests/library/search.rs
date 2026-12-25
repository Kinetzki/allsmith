//! What is found, and in which order.

use allsmith_electronics_model::LibraryRef;
use allsmith_part_library::{Entry, PartKind, PartLibrary};

use crate::support::{Kicad, find, footprint, names, symbol, symbols_file};

const SYMBOLS: [(&str, [&str; 3]); 11] = [
    ("Device", ["C", "Unpolarized capacitor", "cap capacitor"]),
    ("Device", ["R", "Resistor", "R res resistor"]),
    ("Device", ["R_Small", "Resistor, small symbol", "R resistor"]),
    ("Device", ["Thermistor", "Resistor that depends on the temperature", ""]),
    ("Amplifier", ["LM358", "Dual Operational Amplifier, SO-8", "dual opamp"]),
    ("Amplifier", ["LM358B", "Dual Operational Amplifier, SO-8", "dual opamp"]),
    ("Amplifier", ["TLV2371", "Single amplifier", "opamp"]),
    ("Old", ["LM358", "The same as LM358 of the other library", "opamp"]),
    ("Old", ["A1050", "Light dependent resistor", ""]),
    ("Old", ["Device_X", "Anything else", ""]),
    ("Supply", ["+3V3", "Names a net", "global power"]),
];

fn library(kicad: &Kicad) -> PartLibrary {
    for library in ["Device", "Amplifier", "Old", "Supply"] {
        let own = SYMBOLS.iter().filter(|(name, _)| *name == library);
        let own: String =
            own.map(|(_, [name, description, keywords])| symbol(name, description, keywords, &[])).collect();
        kicad.write(&format!("symbols/{library}.kicad_sym"), &symbols_file(&own));
    }
    for (name, description) in [
        ("R_0603_1608Metric", "For reflow"),
        ("R_0603_1608Metric_HandSolder", "For reflow"),
        ("R_Array_4x0603", "Reflow"),
        ("R_0201_0603Metric", "Reflow"),
        ("LED_0603_1608Metric", "For reflow"),
    ] {
        kicad.write(&format!("footprints/Parts_SMD.pretty/{name}.kicad_mod"), &footprint(name, description, &[]));
    }
    kicad.library()
}

#[test]
fn t_lib_01_the_best_matches_come_first() {
    let kicad = Kicad::new();
    let library = library(&kicad);
    let cases: [(&str, &[&str]); 18] = [
        // The whole name, with its library or without, however it is written.
        ("Device:R", &["Device:R", "Device:R_Small"]),
        ("device:r", &["Device:R", "Device:R_Small"]),
        ("Device R", &["Device:R", "Device:R_Small", "Device:Thermistor", "Device:C"]),
        ("lm358", &["Amplifier:LM358", "Old:LM358", "Amplifier:LM358B"]),
        ("+3V3", &["Supply:+3V3"]),
        // The beginning of the name, then words in it, then the rest.
        ("LM", &["Amplifier:LM358", "Old:LM358", "Amplifier:LM358B"]),
        ("small", &["Device:R_Small"]),
        // Of the parts that only mention a word, those with a short description.
        ("resistor", &["Device:R", "Device:R_Small", "Old:A1050", "Device:Thermistor"]),
        // The name of a library counts less than that of a part.
        ("device", &["Old:Device_X", "Device:R", "Device:C", "Device:R_Small", "Device:Thermistor"]),
        ("therm", &["Device:Thermistor"]),
        ("mist", &["Device:Thermistor"]),
        // All words are needed, in any order.
        ("opamp dual", &["Amplifier:LM358", "Amplifier:LM358B"]),
        ("LM358 dual", &["Amplifier:LM358", "Amplifier:LM358B"]),
        ("so-8 lm358b", &["Amplifier:LM358B"]),
        ("unpolarized", &["Device:C"]),
        ("  amplifier   single ", &["Amplifier:TLV2371"]),
        ("resistor capacitor", &[]),
        ("nothing like this", &[]),
    ];
    for (text, expected) in cases {
        let page = find(&library, PartKind::Symbol, text, 0);
        assert_eq!(names(&page), expected, "{text}");
        assert_eq!(page.total as usize, expected.len());
    }
    let cases = [
        (
            "R 0603",
            "R_0603_1608Metric R_0603_1608Metric_HandSolder R_0201_0603Metric LED_0603_1608Metric R_Array_4x0603",
        ),
        // Whole words, then beginnings of words, and only then short descriptions.
        (
            "reflow 0603",
            "LED_0603_1608Metric R_0603_1608Metric R_0603_1608Metric_HandSolder R_0201_0603Metric R_Array_4x0603",
        ),
    ];
    for (text, expected) in cases {
        let footprints = names(&find(&library, PartKind::Footprint, text, 0));
        let expected: Vec<_> = expected.split(' ').map(|name| format!("Parts_SMD:{name}")).collect();
        assert_eq!(footprints, expected, "{text}");
    }
}

#[test]
fn t_lib_01_an_empty_text_lists_everything_by_name() {
    let kicad = Kicad::new();
    let library = library(&kicad);
    let by_name = ["Supply:+3V3", "Old:A1050", "Device:C", "Old:Device_X", "Amplifier:LM358", "Old:LM358"];
    for text in ["", "  "] {
        let page = find(&library, PartKind::Symbol, text, 0);
        assert_eq!(names(&page)[..6], by_name);
        assert_eq!(page.total, 11);
    }
}

#[test]
fn t_lib_01_results_come_in_pages_of_fifty() {
    let kicad = Kicad::new();
    let name = |number: usize| format!("X{number:03}");
    let symbols: String = (0..120).map(|number| symbol(&name(number), "", "", &[])).collect();
    kicad.write("symbols/Many.kicad_sym", &symbols_file(&symbols));
    kicad.write("footprints/Any.pretty/A.kicad_mod", &footprint("A", "", &[]));
    let library = kicad.library();
    for (page, numbers) in [(0, 0..50), (1, 50..100), (2, 100..120), (3, 0..0), (u32::MAX, 0..0)] {
        let found = find(&library, PartKind::Symbol, "x", page);
        assert_eq!(found.total, 120);
        assert_eq!(names(&found), numbers.map(|number| format!("Many:{}", name(number))).collect::<Vec<_>>());
    }
}

#[test]
fn an_entry_counts_each_number_once() {
    let kicad = Kicad::new();
    let pins = ["1", "2", "[3-5]", "2", "[7,8]"];
    kicad.write("symbols/A.kicad_sym", &symbols_file(&symbol("S", "A symbol", "word", &pins)));
    kicad.write("footprints/B.pretty/F.kicad_mod", &footprint("F", "A footprint", &["1", "2", "2", ""]));
    let library = kicad.library();
    let entry = |library: &str, name: &str, description: &str, pins: u32| Entry {
        name: LibraryRef::new(library, name),
        description: description.to_owned(),
        pins,
    };
    assert_eq!(find(&library, PartKind::Symbol, "word", 0).entries, [entry("A", "S", "A symbol", 7)]);
    assert_eq!(find(&library, PartKind::Footprint, "", 0).entries, [entry("B", "F", "A footprint", 2)]);
}
