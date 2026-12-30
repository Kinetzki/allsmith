//! T-ERC-11: two plugs are compared pin by pin.

use allsmith_circuit_checker::{Plug, compare_plugs, is_plug};
use allsmith_electronics_model::{PinKind::*, testing::Sample, *};

use crate::common::*;

/// `J1` with these pins, each with the name of its net, or an empty one if it is open.
fn plug(pins: &[(&str, &str)]) -> Sample {
    let drawn: Vec<PinOf> = pins.iter().map(|(number, _)| (*number, "", Passive)).collect();
    let used = pins.iter().filter(|(_, net)| !net.is_empty());
    used.fold(parts(&[("J1", &drawn)]), |sample, (number, net)| sample.connect(net, &[("J1", number)]))
}

/// Each wire as `Same: 1 GND, 1 GND`. A pin that is missing is `-`.
fn compared(one: &Sample, other: &Sample, is_reversed: bool) -> Vec<String> {
    let states = [one, other].map(state);
    let plugs = states.each_ref().map(|state| {
        let component = state.circuit.by_reference("J1").expect("each has a plug");
        Plug { state, component }
    });
    let wires = compare_plugs(plugs[0], plugs[1], is_reversed).into_iter().map(|wire| {
        let [one, other] = [wire.one, wire.other].map(|pin| {
            let pin = pin.map(|pin| format!("{} {}", pin.number, pin.net.map_or("open".into(), |net| net.to_string())));
            pin.unwrap_or("-".into())
        });
        format!("{:?}: {one}, {other}", wire.fit)
    });
    wires.collect()
}

#[test]
fn t_erc_11_equal_names_fit_and_others_are_listed_first() {
    let one = plug(&[("1", "BATT"), ("2", "GND"), ("3", "CURR"), ("4", "/ESC/TLM"), ("5", ""), ("6", "M1"), ("7", "")]);
    let other = plug(&[("1", "+BATT"), ("2", "AGND"), ("3", "curr"), ("4", "TLM"), ("5", ""), ("6", ""), ("7", "M2")]);
    let expected = [
        "Different: 1 BATT, 1 +BATT",
        "OneSide: 6 M1, 6 open",
        "OneSide: 7 open, 7 M2",
        "Same: 2 GND, 2 AGND",
        "Same: 3 CURR, 3 curr",
        "Same: 4 /ESC/TLM, 4 TLM",
        "Open: 5 open, 5 open",
    ];
    assert_eq!(compared(&one, &other, false), expected);
}

#[test]
fn t_erc_11_a_supply_on_ground_is_worse_than_anything_else() {
    let pins = [("1", "+3V3"), ("2", "SDA"), ("3", "VIN"), ("4", "GND")];
    let mut one = plug(&pins);
    supply(&mut one, "+3V3", (0, 0));
    add_part(&mut one, "REGULATOR", &[&[("1", "VIN", PowerInput)]]);
    let one = one.with("REGULATOR", &["U1"]).connect("VIN", &[("U1", "1")]);
    let other = plug(&[("1", "GND"), ("2", "GND"), ("3", "GND"), ("4", "SCL")]);
    let expected = [
        "SupplyOnGround: 1 +3V3, 1 GND",
        "SupplyOnGround: 3 VIN, 3 GND",
        "Different: 2 SDA, 2 GND",
        "Different: 4 GND, 4 SCL",
    ];
    assert_eq!(compared(&one, &other, false), expected, "by a supply symbol, and by a supply pin");
    let turned = compared(&other, &one, false);
    assert_eq!(turned[..2], ["SupplyOnGround: 1 GND, 1 +3V3", "SupplyOnGround: 3 GND, 3 VIN"], "on either side");

    let reversed = compared(&one, &one, true);
    let expected = [
        "SupplyOnGround: 1 +3V3, 4 GND",
        "SupplyOnGround: 4 GND, 1 +3V3",
        "Different: 2 SDA, 3 VIN",
        "Different: 3 VIN, 2 SDA",
    ];
    assert_eq!(reversed, expected, "what happens to a plug that is put in the wrong way around");
}

#[test]
fn t_erc_11_the_plugs_may_have_different_numbers_of_pins() {
    let six = plug(&[("1", "A"), ("2", "B"), ("3", "C"), ("10", "D"), ("11", "E"), ("12", "F")]);
    let eight = plug(&[
        ("1", "A"),
        ("2", "B"),
        ("3", "C"),
        ("10", "D"),
        ("11", "E"),
        ("12", "F"),
        ("13", "G"),
        ("14", ""),
        ("MP", "GND"),
    ]);
    let straight = compared(&six, &eight, false);
    let expected = ["OneSide: -, 13 G", "Same: 1 A, 1 A", "Same: 2 B, 2 B", "Same: 3 C, 3 C", "Same: 10 D, 10 D"];
    assert_eq!(straight[..5], expected);
    assert_eq!(straight[7..], ["Open: -, 14 open"], "and no pad that only holds the plug");
    let reversed = compared(&six, &eight, true);
    assert_eq!(reversed[..2], ["Different: 2 B, 13 G", "Different: 3 C, 12 F"], "counted from the other end");
    assert!(reversed.contains(&"OneSide: 1 A, 14 open".into()), "{reversed:?}");
    assert!(reversed.contains(&"OneSide: -, 1 A".into()), "{reversed:?}");
}

#[test]
fn t_erc_11_pins_with_letters_meet_among_themselves() {
    let one = plug(&[("A1", "GND"), ("A2", "TX"), ("A3", "VBUS"), ("B1", "CC"), ("B2", "D"), ("S1", "GND")]);
    let other = plug(&[("A1", "VBUS"), ("A2", "TX"), ("A3", "GND"), ("B1", "D"), ("B2", "CC"), ("S1", "GND")]);
    let reversed = compared(&one, &other, true);
    let expected = [
        "Same: A1 GND, A3 GND",
        "Same: A2 TX, A2 TX",
        "Same: A3 VBUS, A1 VBUS",
        "Same: B1 CC, B2 CC",
        "Same: B2 D, B1 D",
        "Same: S1 GND, S1 GND",
    ];
    assert_eq!(reversed, expected);
    let straight = compared(&one, &other, false);
    assert_eq!(straight.iter().filter(|wire| wire.starts_with("Different")).count(), 4, "{straight:?}");
}

#[test]
fn t_erc_11_a_net_that_nobody_has_named_does_not_fit_by_its_name() {
    let mut one = plug(&[("1", ""), ("2", "")]).with("R", &["R1"]);
    let [pin, end] = [end_of(&one, "J1", "1"), end_of(&one, "R1", "1")];
    draw(&mut one, &[(pin, (pin.0, end.1)), ((pin.0, end.1), end)]);
    let named = state(&one).netlist.nets()[0].name.clone();
    let wire = format!("Unnamed: 1 {named}, 1 {named}");
    assert_eq!(compared(&one, &one, false), [&*wire, "Open: 2 open, 2 open"], "although it is called the same");
    let ground = plug(&[("1", "GND"), ("2", "")]);
    let expected = [format!("Different: 1 {named}, 1 GND"), "Open: 2 open, 2 open".into()];
    assert_eq!(compared(&one, &ground, false), expected, "ground is always named");
}

#[test]
fn t_erc_11_a_plug_is_known_by_its_letters_or_its_library() {
    let two: &[PinOf] = &[("1", "", Passive), ("2", "", Passive)];
    let looks_like_one = |reference: &str, library: &str, pins: &[PinOf]| {
        let mut sample = parts(&[(reference, pins)]);
        change_symbol(&mut sample, reference, |symbol| symbol.source = Some(LibraryRef::new(library, "Part")));
        is_plug(&sample.circuit.components[0], sample.symbol(reference))
    };
    let cases = [
        ("J1", "Own", two, true),
        ("CN12", "Own", two, true),
        ("j3", "Own", two, true),
        ("X1", "Connector_Generic", two, true),
        ("X1", "Oscillator", two, false),
        ("JP1", "Jumper", two, false),
        ("U1", "Own", two, false),
        ("J1", "Connector", &two[..1], false),
        ("J1", "Connector", &[two[0], ("MP", "", Passive)], false),
        ("J1", "Connector", &[two[0], two[0]], false),
    ];
    for (reference, library, pins, expected) in cases {
        assert_eq!(looks_like_one(reference, library, pins), expected, "{reference} of {library}, {pins:?}");
    }
}
