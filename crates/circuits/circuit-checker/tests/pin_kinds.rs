//! T-ERC-01: kinds of pins that must not be on one net.

mod common;

use allsmith_electronics_model::{PinKind::*, testing::Sample, *};
use allsmith_electronics_state::CircuitRule;

use common::*;

const KINDS: [PinKind; 12] = [
    Input,
    Output,
    Bidirectional,
    TriState,
    Passive,
    Free,
    Unspecified,
    PowerInput,
    PowerOutput,
    OpenCollector,
    OpenEmitter,
    NotConnected,
];

const CONFLICT: &[CircuitRule] = &[CircuitRule::PinToPin];

/// `e` for an error, `w` for a warning, as the program `kicad-cli` of KiCad 10.0.8 reports it for two such pins with a
/// wire between them. `x` is the warning that a pin which must stay open is connected.
const TABLE: [&str; 12] = [
    "......w....x",
    ".e.w..w.eeex",
    "......w.w.wx",
    ".w....wwewwx",
    "......w....x",
    "...........x",
    "wwwww.wwwwwx",
    "...w..w....x",
    ".ewe..w.eeex",
    ".e.w..w.e..x",
    ".eww..w.e..x",
    "xxxxxxxxxxxx",
];

#[test]
fn t_erc_01_every_pair_of_kinds_is_judged_as_in_kicads_table() {
    for (a, row) in KINDS.into_iter().zip(TABLE) {
        for (b, expected) in KINDS.into_iter().zip(row.chars()) {
            let mut sample = parts(&[("U1", &[("1", "", a)]), ("U2", &[("1", "", b)])]);
            let wire = (end_of(&sample, "U1", "1"), end_of(&sample, "U2", "1"));
            draw(&mut sample, &[wire]);
            let found = rules(&sample);
            let conflicts: Vec<_> = found.iter().filter(|rule| rule.ends_with("pin_to_pin")).collect();
            let is_open_pin_joined = found.iter().any(|rule| rule == "warning no_connect_connected");
            let expected_conflicts: &[&str] = match expected {
                'e' => &["error pin_to_pin"],
                'w' => &["warning pin_to_pin"],
                _ => &[],
            };
            assert_eq!(conflicts, expected_conflicts, "{a:?} and {b:?}");
            assert_eq!(is_open_pin_joined, expected == 'x', "{a:?} and {b:?}");
        }
    }
}

#[test]
fn t_erc_01_pins_are_joined_by_names_on_other_pages_as_well() {
    let pins = |name| [("3", name, Output)];
    let mut sample = parts(&[("U1", &pins("TX")), ("U2", &pins("~{TXD}"))]).connect("SDA", &[("U1", "3"), ("U2", "3")]);
    let page = Page::new(PageId::new(), "Page 2");
    component(&mut sample, "U2").units[0].page = page.id;
    sample.circuit.pages.push(page.into());

    assert_eq!(texts(&sample, CONFLICT), ["error: the outputs U1.3 (TX) and U2.3 (TXD) are on the same net SDA"]);
    assert_eq!(places(&sample, CONFLICT), [(vec!["U1.3".into(), "U2.3".into()], end_of(&sample, "U1", "3"))]);
}

/// Five outputs would make ten pairs.
#[test]
fn t_erc_01_each_pin_is_named_with_the_nearest_that_it_must_not_meet() {
    let output: &[PinOf] = &[("1", "", Output)];
    let mut sample = parts(&[("U1", output), ("U2", output), ("U3", output), ("U4", output)])
        .connect("X", &[("U1", "1"), ("U2", "1"), ("U3", "1"), ("U4", "1")]);
    let at = |x| Point::um(x, 50_800);
    for (reference, x) in [("U1", 0), ("U2", 101_600), ("U3", 25_400), ("U4", 76_200)] {
        component(&mut sample, reference).units[0].at = at(x);
    }
    let expected = [
        "error: the outputs U1.1 and U3.1 are on the same net X",
        "error: the outputs U2.1 and U4.1 are on the same net X",
        "error: the outputs U3.1 and U4.1 are on the same net X",
    ];
    assert_eq!(texts(&sample, CONFLICT), expected);
}

#[test]
fn t_erc_01_the_odd_pin_is_named_first_and_the_worst_conflict_wins() {
    let sample = parts(&[
        ("U1", &[("1", "", Output)]),
        ("U2", &[("1", "", Passive)]),
        ("U3", &[("1", "B", Unspecified)]),
        ("U4", &[("1", "OC", OpenCollector)]),
        ("U5", &[("1", "", TriState)]),
    ]);
    let all = [("U1", "1"), ("U2", "1"), ("U3", "1"), ("U4", "1"), ("U5", "1")];
    let expected = [
        "error: the open collector U4.1 (OC) and the output U1.1 are on the same net X",
        "warning: the unspecified pin U3.1 (B) and the passive pin U2.1 are on the same net X",
        "warning: the tri-state pin U5.1 and the output U1.1 are on the same net X",
    ];
    assert_eq!(texts(&sample.connect("X", &all), CONFLICT), expected);
}

#[test]
fn t_erc_01_supply_symbols_and_marks_take_part() {
    let mut sample = parts(&[("U1", &[("1", "OUT", PowerOutput)]), ("U2", &[("1", "EN", TriState)])]);
    add_flag(&mut sample);
    let (out, enable) = (end_of(&sample, "U1", "1"), end_of(&sample, "U2", "1"));
    supply(&mut sample, "PWR_FLAG", out);
    supply(&mut sample, "GND", enable);
    let expected = [
        "error: the power output U1.1 (OUT) and the mark PWR_FLAG are on the same net Net-(U1-OUT)",
        "warning: the tri-state pin U2.1 (EN) and the supply symbol GND are on the same net GND",
    ];
    assert_eq!(texts(&sample, CONFLICT), expected);
    let items = [vec!["U1.1".to_owned(), "the symbol PWR_FLAG".into()], vec!["U2.1".into(), "the symbol GND".into()]];
    assert_eq!(places(&sample, CONFLICT), items.into_iter().zip([out, enable]).collect::<Vec<_>>());

    let mut two_flags = Sample::new().with("R", &["R1"]);
    add_flag(&mut two_flags);
    let (a, b) = ((25_400, 105_410), (25_400, 107_950));
    draw(&mut two_flags, &[(a, b)]);
    supply(&mut two_flags, "PWR_FLAG", a);
    supply(&mut two_flags, "PWR_FLAG", b);
    let expected = ["error: the mark PWR_FLAG and another one are on the same net Net-(R1-Pad1)"];
    assert_eq!(texts(&two_flags, CONFLICT), expected);
}

/// Symbols have several pins at one place when they are connected inside the part.
#[test]
fn t_erc_01_pins_that_lie_on_each_other_do_not_conflict() {
    let stacked = |names: [&str; 2], kinds: [PinKind; 2]| {
        let mut sample = parts(&[("U1", &[("1", names[0], kinds[0]), ("2", names[1], kinds[1])])]);
        change_symbol(&mut sample, "U1", |symbol| symbol.units[0].pins[1].at = symbol.units[0].pins[0].at);
        sample
    };
    let conflicts = |names, kinds| texts(&stacked(names, kinds), CONFLICT);
    assert_eq!(conflicts(["OUT", "OUT"], [Output, Output]), [""; 0]);
    assert_eq!(conflicts(["OUT", "OUT"], [Unspecified, Passive]), [""; 0]);
    let expected = ["error: the outputs U1.1 (A) and U1.2 (B) are on the same net Net-(U1-A)"];
    assert_eq!(conflicts(["A", "B"], [Output, Output]), expected);
    let expected =
        ["error: the output U1.1 (OUT) and the power output U1.2 (OUT) are on the same net Net-(U1-OUT-Pad1)"];
    assert_eq!(conflicts(["OUT", "OUT"], [Output, PowerOutput]), expected);
}
