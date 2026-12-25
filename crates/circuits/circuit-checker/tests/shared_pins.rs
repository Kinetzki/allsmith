//! T-ERC-04: pins that are drawn in several places and lead to different nets there.

mod common;

use allsmith_electronics_model::{PinKind::*, testing::Sample, *};
use allsmith_electronics_state::CircuitRule;

use common::*;

const SPLIT: &[CircuitRule] = &[CircuitRule::DifferentUnitNet];

/// Two amplifiers that both show the supply pin 4, and a resistor.
fn amplifiers() -> (Sample, [At; 2]) {
    let mut sample = Sample::new();
    let unit = |output| [(output, "OUT", Output), ("4", "V-", PowerInput)];
    add_part(&mut sample, "DUAL", &[&unit("1"), &unit("7")]);
    let mut sample = sample.with("DUAL", &["U1"]).with("R", &["R1"]);
    place_two_units(&mut sample);
    (sample, [(25_400, 48_260), (50_800, 48_260)])
}

/// Of U1, side by side.
fn place_two_units(sample: &mut Sample) {
    let units = &mut component(sample, "U1").units;
    let at = |unit, x| UnitPlace { unit, at: Point::um(x, 50_800), ..units[0] };
    *units = vec![at(1, 25_400), at(2, 50_800)];
}

#[test]
fn t_erc_04_a_pin_on_two_named_nets_is_an_error() {
    let (mut sample, [first, second]) = amplifiers();
    label(&mut sample, "VEE", first);
    label(&mut sample, "GND", second);
    let mut sample = sample.connect("GND", &[("R1", "1")]).connect("VEE", &[("R1", "2")]);
    let expected =
        ["error: pin 4 of U1 (V-, power input) is drawn in several places, which lead to the nets GND and VEE"];
    assert_eq!(texts(&sample, SPLIT), expected);
    assert_eq!(places(&sample, SPLIT), [(vec!["U1.4".to_owned()], first)], "where it leads to the other net");
    unused(&mut sample, &[("U1", "1"), ("U1", "7")]);
    let expected = ["error power_pin_not_driven", "error different_unit_net"];
    assert_eq!(rules(&sample), expected, "neither the names nor the resistor are mistakes of their own");
}

#[test]
fn t_erc_04_a_pin_on_a_named_and_on_an_automatic_net_is_an_error() {
    let (mut sample, [first, second]) = amplifiers();
    label(&mut sample, "VEE", first);
    let (end, x) = (end_of(&sample, "R1", "2"), 60_960);
    draw(&mut sample, &[(second, (x, second.1)), ((x, second.1), (x, end.1)), ((x, end.1), end)]);
    let expected = [
        "error: pin 4 of U1 (V-, power input) is drawn in several places, which lead to the nets VEE and Net-(U1B-V-)",
    ];
    assert_eq!(texts(&sample, SPLIT), expected);
    assert_eq!(places(&sample, SPLIT), [(vec!["U1.4".to_owned()], second)]);
    let open = [CircuitRule::PinNotConnected, CircuitRule::MultipleNetNames, CircuitRule::UnconnectedWireEndpoint];
    let expected = [
        "error: pin 1 of U1 (OUT, output) is not connected",
        "error: pin 7 of U1 (OUT, output) is not connected",
        "error: pin 1 of R1 (passive) is not connected",
    ];
    assert_eq!(texts(&sample, &open), expected, "pin 2 of R1 leads to something");
}

#[test]
fn t_erc_04_a_pin_with_one_net_at_all_its_places_is_fine() {
    let (sample, [first, second]) = amplifiers();
    let mut same = sample.clone();
    label(&mut same, "VEE", first);
    assert_eq!(texts(&same, SPLIT), [""; 0], "nothing is at the second place");
    label(&mut same, "VEE", second);
    assert_eq!(texts(&same, SPLIT), [""; 0], "the same name");
    let mut wire = sample;
    draw(&mut wire, &[(first, second)]);
    assert_eq!(texts(&wire, SPLIT), [""; 0], "a wire between them");
}

#[test]
fn t_erc_04_a_wire_at_the_second_place_of_a_pin_is_on_the_net_of_the_pin() {
    let (mut sample, [first, second]) = amplifiers();
    label(&mut sample, "VEE", first);
    draw(&mut sample, &[(second, (second.0, 40_640))]);
    let rules = [CircuitRule::WireDangling, CircuitRule::UnconnectedWireEndpoint, CircuitRule::DifferentUnitNet];
    assert_eq!(texts(&sample, &rules), ["warning: a wire of the net VEE ends without a connection"]);
}

#[test]
fn t_erc_04_two_pins_that_meet_only_at_the_second_unit_are_an_error() {
    let mut sample = Sample::new();
    let unit: &[PinOf] = &[("8", "V+", PowerInput), ("4", "V-", PowerInput)];
    add_part(&mut sample, "TWO", &[unit, unit]);
    let mut sample = sample.with("TWO", &["U1"]);
    place_two_units(&mut sample);
    label(&mut sample, "VCC", (25_400, 50_800));
    label(&mut sample, "VEE", (25_400, 48_260));
    draw(&mut sample, &[((50_800, 50_800), (50_800, 48_260))]);
    let expected =
        ["error: pin 4 of U1 (V-, power input) is drawn in several places, which lead to the nets VEE and VCC"];
    assert_eq!(texts(&sample, SPLIT), expected);
    assert_eq!(places(&sample, SPLIT), [(vec!["U1.4".to_owned()], (50_800, 48_260))]);
}

#[test]
fn t_erc_04_the_same_number_twice_in_one_unit_is_one_pin() {
    let mut sample = parts(&[("U1", &[("4", "V-", Passive), ("5", "", Passive), ("4", "V-", Passive)])]);
    let below = end_of(&sample, "U1", "4");
    label(&mut sample, "GND", (below.0, below.1 + 5_080));
    label(&mut sample, "VEE", below);
    let expected = ["error: pin 4 of U1 (V-, passive) is drawn in several places, which lead to the nets GND and VEE"];
    assert_eq!(texts(&sample, SPLIT), expected);
    assert_eq!(places(&sample, SPLIT), [(vec!["U1.4".to_owned()], below)]);
}
