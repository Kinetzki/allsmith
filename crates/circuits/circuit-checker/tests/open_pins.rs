//! T-ERC-02: pins that lead nowhere, and pins that are to lead nowhere but do.

mod common;

use allsmith_electronics_model::{PinKind::*, testing::Sample};
use allsmith_electronics_state::CircuitRule;

use common::*;

const OPEN: &[CircuitRule] = &[CircuitRule::PinNotConnected];
const JOINED: &[CircuitRule] = &[CircuitRule::NoConnectConnected];

#[test]
fn t_erc_02_a_pin_without_a_connection_is_an_error() {
    let mut sample = parts(&[("U1", &[("1", "VDD", PowerInput), ("3", "~{RESET}", Input), ("4", "4", Passive)])]);
    let expected = [
        "error: pin 1 of U1 (VDD, power input) is not connected",
        "error: pin 3 of U1 (RESET, input) is not connected",
        "error: pin 4 of U1 (passive) is not connected",
    ];
    assert_eq!(texts(&sample, OPEN), expected);
    assert_eq!(rules(&sample), ["error pin_not_connected"; 3], "that nothing drives them is no second mistake");
    let ends = ["1", "3", "4"].map(|number| (vec![format!("U1.{number}")], end_of(&sample, "U1", number)));
    assert_eq!(places(&sample, OPEN), ends);

    unused(&mut sample, &[("U1", "1"), ("U1", "3"), ("U1", "4")]);
    assert_eq!(rules(&sample), [""; 0], "all are marked as unused");
}

#[test]
fn t_erc_02_only_what_leads_to_something_else_connects_a_pin() {
    let pins: &[PinOf] = &[("1", "", Passive)];
    let sample = || parts(&[("U1", pins), ("U2", pins)]);
    let (one, other) = (end_of(&sample(), "U1", "1"), end_of(&sample(), "U2", "1"));
    let first = ["error: pin 1 of U1 (passive) is not connected"];
    let second = "error: pin 1 of U2 (passive) is not connected";

    let mut with_open_wire = sample();
    draw(&mut with_open_wire, &[(one, (one.0, 50_800))]);
    assert_eq!(texts(&with_open_wire, OPEN), [first[0], second]);

    let mut with_wire = sample();
    draw(&mut with_wire, &[(one, other)]);
    assert_eq!(texts(&with_wire, OPEN), [""; 0]);

    let mut with_label = sample();
    label(&mut with_label, "SDA", other);
    assert_eq!(texts(&with_label, OPEN), first);
    assert_eq!(texts(&sample().connect("SDA", &[("U2", "1")]), OPEN), first);

    let mut with_supply = sample();
    supply(&mut with_supply, "GND", other);
    assert_eq!(texts(&with_supply, OPEN), first);

    let mut touching = sample();
    let place = touching.circuit.components[0].units[0];
    component(&mut touching, "U2").units[0] = place;
    assert_eq!(texts(&touching, OPEN), [""; 0]);
}

#[test]
fn t_erc_02_some_pins_may_or_must_stay_open() {
    let sample = parts(&[("U1", &[("1", "ANY", Free), ("2", "NC", NotConnected)])]);
    assert_eq!(rules(&sample), [""; 0]);
}

/// The library has pins that lie on each other because they are connected inside the part.
#[test]
fn t_erc_02_pins_that_lie_on_each_other_count_once() {
    let mut sample = parts(&[("U1", &[("1", "GND", Passive), ("2", "GND", PowerInput), ("3", "GND", Passive)])]);
    change_symbol(&mut sample, "U1", |symbol| {
        let at = symbol.units[0].pins[0].at;
        symbol.units[0].pins.iter_mut().for_each(|pin| pin.at = at);
    });
    assert_eq!(texts(&sample, OPEN), ["error: pin 2 of U1 (GND, power input) is not connected"]);
    unused(&mut sample, &[("U1", "3")]);
    assert_eq!(rules(&sample), [""; 0], "the mark at one of them is a mark at all");
}

#[test]
fn t_erc_02_hidden_supply_pins_are_connected_by_their_name() {
    let mut sample = parts(&[("U1", &[("14", "VCC", PowerInput)]), ("U2", &[("8", "VCC", PowerInput)])]);
    let hide = |sample: &mut _, name| change_symbol(sample, name, |symbol| symbol.units[0].pins[0].hidden = true);
    hide(&mut sample, "U1");
    let expected = [
        "error: pin 14 of U1 (VCC, power input) is not connected",
        "error: pin 8 of U2 (VCC, power input) is not connected",
    ];
    assert_eq!(texts(&sample, OPEN), expected, "a hidden pin alone, and one that names nothing");
    hide(&mut sample, "U2");
    assert_eq!(texts(&sample, OPEN), [""; 0]);
}

/// It is connected with all others of its name, but nobody draws one that touches nothing.
#[test]
fn t_erc_02_a_supply_symbol_has_to_touch_something() {
    let mut sample = Sample::new().with("R", &["R1"]).connect("GND", &[("R1", "1"), ("R1", "2")]);
    add_flag(&mut sample);
    supply(&mut sample, "GND", (50_800, 50_800));
    supply(&mut sample, "PWR_FLAG", (76_200, 50_800));
    supply(&mut sample, "PWR_FLAG", (76_200, 50_800));
    let expected = [
        "error: the supply symbol GND is not connected",
        "error: the mark PWR_FLAG is not connected",
        "error: the mark PWR_FLAG is not connected",
    ];
    assert_eq!(texts(&sample, OPEN), expected);
    let at = [("the symbol GND", 50_800), ("the symbol PWR_FLAG", 76_200), ("the symbol PWR_FLAG", 76_200)];
    assert_eq!(places(&sample, OPEN), at.map(|(name, x)| (vec![name.to_owned()], (x, 50_800))));

    draw(&mut sample, &[((40_640, 50_800), (60_960, 50_800))]);
    supply(&mut sample, "GND", (76_200, 50_800));
    assert_eq!(texts(&sample, OPEN), [""; 0], "on the middle of a wire, and two at one place");
}

#[test]
fn t_erc_02_a_mark_on_a_connected_pin_is_a_warning() {
    let pins: &[PinOf] = &[("1", "A", Passive), ("2", "B", Passive)];
    let mut sample = parts(&[("U1", pins), ("U2", pins), ("U3", pins)]).connect("X", &[("U3", "1")]);
    unused(&mut sample, &[("U1", "1"), ("U1", "2"), ("U2", "2"), ("U3", "2")]);
    let ends = [("U1", "1"), ("U2", "1"), ("U2", "2"), ("U3", "2")].map(|(part, pin)| end_of(&sample, part, pin));
    draw(&mut sample, &[(ends[0], ends[1])]);
    supply(&mut sample, "GND", ends[2]);
    label(&mut sample, "SPARE", ends[3]);
    let expected = [
        "warning: pin 1 of U1 (A, passive) is marked as unused, but connected with U2.1 (A)",
        "warning: pin 2 of U2 (B, passive) is marked as unused, but connected with the supply symbol GND",
    ];
    assert_eq!(texts(&sample, JOINED), expected, "a name alone leads to nothing");
    let items = [vec!["U1.1".to_owned(), "U2.1".into()], vec!["U2.2".into(), "the symbol GND".into()]];
    assert_eq!(places(&sample, JOINED), items.into_iter().zip([ends[0], ends[2]]).collect::<Vec<_>>());
}

#[test]
fn t_erc_02_a_pin_that_must_stay_open_connects_with_nothing() {
    let nc: &[PinOf] = &[("7", "NC", NotConnected)];
    let sample = || parts(&[("U1", nc), ("U2", &[("1", "A", Passive)])]);
    let end = end_of(&sample(), "U1", "7");
    let found = |change: &dyn Fn(&mut Sample)| {
        let mut sample = sample();
        change(&mut sample);
        let places = places(&sample, JOINED).into_iter().map(|(items, at)| {
            assert_eq!(at, end);
            items.join(" ")
        });
        let texts = texts(&sample, JOINED).into_iter().zip(places);
        texts.map(|(text, items)| format!("{text} [{items}]")).collect::<Vec<_>>()
    };
    let start = "warning: pin 7 of U1 (NC) must stay open, but";
    let cases: [(&str, Change, &str); 6] = [
        ("a wire", &|sample| draw(sample, &[(end, (end.0, 50_800))]), "a wire is connected to it [U1.7 wire 0]"),
        (
            "over it",
            &|sample| draw(sample, &[((0, end.1), (30_480, end.1))]),
            "a wire is connected to it [U1.7 wire 0]",
        ),
        ("a label", &|sample| label(sample, "SDA", end), "the name SDA is connected to it [U1.7 SDA]"),
        (
            "a name of its own",
            &|sample| *sample = sample.clone().connect("SDA", &[("U1", "7")]),
            "the name SDA is connected to it [U1.7]",
        ),
        (
            "a supply",
            &|sample| supply(sample, "GND", end),
            "the supply symbol GND is connected to it [U1.7 the symbol GND]",
        ),
        (
            "a pin",
            &|sample| {
                let place = sample.circuit.components[0].units[0];
                component(sample, "U2").units[0] = place;
            },
            "U2.1 (A) is connected to it [U1.7 U2.1]",
        ),
    ];
    for (case, change, expected) in cases {
        assert_eq!(found(change), [format!("{start} {expected}")], "{case}");
    }
    let nothing: [&str; 0] = [];
    let same_place = |sample: &mut Sample| {
        let place = sample.circuit.components[0].units[0];
        let mut other = sample.component("U1", "U3");
        other.units[0] = place;
        sample.circuit.components.push(other.into());
    };
    assert_eq!(found(&same_place), nothing, "another such pin");
}

#[test]
fn t_erc_02_a_net_with_a_component_whose_symbol_is_missing_is_not_open() {
    let mut sample = parts(&[("U1", &[("1", "", Passive)]), ("U2", &[("1", "", Passive)])]);
    let sample_of = |sample: &Sample| texts(sample, OPEN);
    assert_eq!(sample_of(&sample).len(), 2);
    sample = sample.connect("X", &[("U1", "1"), ("U2", "1")]);
    sample.symbols.retain(|symbol| symbol.name != "U2");
    assert_eq!(rules(&sample), [""; 0]);
    unused(&mut sample, &[("U1", "1")]);
    let end = end_of(&sample, "U1", "1");
    label(&mut sample, "X", end);
    let expected = ["warning: pin 1 of U1 (passive) is marked as unused, but connected with another pin"];
    assert_eq!(texts(&sample, JOINED), expected);
}
