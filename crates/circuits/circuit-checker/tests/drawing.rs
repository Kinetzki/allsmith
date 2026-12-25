//! T-ERC-04: loose wires, units without a place, what lies beside the grid, and ground pins elsewhere.

mod common;

use allsmith_electronics_model::{PinKind::*, testing::Sample, *};
use allsmith_electronics_state::{CircuitRule, PageItem};

use common::*;

const FLOATING: &[CircuitRule] = &[CircuitRule::WireDangling];
const LOOSE_END: &[CircuitRule] = &[CircuitRule::UnconnectedWireEndpoint];
const OFF_GRID: &[CircuitRule] = &[CircuitRule::EndpointOffGrid];
const GROUND: &[CircuitRule] = &[CircuitRule::GroundPinNotGround];
const MISSING: &[CircuitRule] = &[
    CircuitRule::MissingPowerPin,
    CircuitRule::MissingInputPin,
    CircuitRule::MissingBidiPin,
    CircuitRule::MissingUnit,
];

#[test]
fn t_erc_04_a_loose_wire_end_is_a_warning() {
    let mut sample = Sample::new().with("R", &["R1", "R2"]);
    let (first, second) = (end_of(&sample, "R1", "1"), end_of(&sample, "R2", "1"));
    let above = (first.0, first.1 + 5_080);
    draw(&mut sample, &[(above, first), (first, second)]);
    assert_eq!(texts(&sample, LOOSE_END), ["warning: a wire of the net Net-(R1-Pad1) ends without a connection"]);
    assert_eq!(places(&sample, LOOSE_END), [(vec!["wire 0".to_owned()], above)]);
    assert_eq!(texts(&sample, FLOATING), [""; 0]);

    let level = |y: i64| ((above.0 - 5_080, y), (above.0 + 5_080, y));
    let ends_there: [(&str, Change); 5] = [
        ("a name", &|sample| label(sample, "SDA", above)),
        ("a supply symbol", &|sample| supply(sample, "GND", above)),
        ("another wire", &|sample| draw(sample, &[(above, level(above.1).1), (level(above.1).1, second)])),
        ("the middle of another wire", &|sample| {
            draw(sample, &[level(above.1), (level(above.1).0, first), (level(above.1).1, second)]);
        }),
        ("a longer wire on the same line", &|sample| {
            draw(sample, &[((above.0, above.1 + 5_080), first), ((above.0, above.1 + 5_080), second)]);
        }),
    ];
    for (case, stand) in ends_there {
        let mut sample = sample.clone();
        stand(&mut sample);
        assert_eq!(texts(&sample, LOOSE_END), [""; 0], "{case}");
    }
}

#[test]
fn t_erc_04_a_wire_with_two_loose_ends_counts_once() {
    let mut sample = Sample::new().with("R", &["R1"]);
    let end = end_of(&sample, "R1", "1");
    draw(&mut sample, &[((0, end.1), (50_800, end.1))]);
    assert_eq!(places(&sample, LOOSE_END), [(vec!["wire 0".to_owned()], (0, end.1))]);
}

#[test]
fn t_erc_04_wires_that_connect_nothing_are_one_error_for_each_group() {
    let mut sample = Sample::new().with("R", &["R1"]);
    let corner = [((0, 0), (0, 12_700)), ((50_800, 0), (50_800, 12_700)), ((0, 12_700), (12_700, 12_700))];
    draw(&mut sample, &corner);
    draw(&mut sample, &[((5_080, 12_700), (5_080, 25_400)), ((2_540, 0), (2_540, 25_400))]);
    let expected = [
        "error: 3 wires are connected with each other, but with nothing else",
        "error: a wire is not connected to anything",
        "error: a wire is not connected to anything",
    ];
    assert_eq!(texts(&sample, FLOATING), expected, "a crossing connects nothing");
    let items = [&["wire 0", "wire 2", "wire 3"][..], &["wire 1"], &["wire 4"]];
    let items = items.map(|wires| wires.iter().map(|wire| (*wire).to_owned()).collect::<Vec<_>>());
    let at = [(0, 0), (50_800, 0), (2_540, 0)];
    assert_eq!(places(&sample, FLOATING), items.into_iter().zip(at).collect::<Vec<_>>());
    assert_eq!(texts(&sample, LOOSE_END), [""; 0], "their ends are no further mistakes");

    let at_pin = end_of(&sample, "R1", "2");
    draw(&mut sample, &[((12_700, 12_700), at_pin)]);
    assert_eq!(texts(&sample, FLOATING), &expected[1..]);
}

#[test]
fn t_erc_04_a_wire_from_a_pin_that_must_stay_open_connects_nothing() {
    let mut sample = parts(&[("U1", &[("7", "NC", NotConnected)])]);
    let end = end_of(&sample, "U1", "7");
    draw(&mut sample, &[(end, (0, end.1))]);
    assert_eq!(rules(&sample), ["error wire_dangling", "warning no_connect_connected"]);
}

#[test]
fn t_erc_04_what_lies_beside_the_grid_is_a_warning() {
    let mut sample = Sample::new().with("MCU", &["U1"]).with("R", &["R1"]);
    component(&mut sample, "U1").units[0].at = Point::um(25_401, 101_600);
    draw(&mut sample, &[((0, 0), (1_270, 2_540)), ((0, 0), (1_270, 2_541)), ((635, 0), (0, 1))]);
    let vertical = ((-1_270, 0), (-1_270, -2_540));
    draw(&mut sample, &[vertical]);
    supply(&mut sample, "GND", (0, 635));
    let expected = [
        "warning: a wire ends off the grid of 1.27 mm",
        "warning: a wire ends off the grid of 1.27 mm",
        "warning: pin 1 of U1 (VDD, power input) is off the grid of 1.27 mm",
        "warning: the supply symbol GND is off the grid of 1.27 mm",
    ];
    assert_eq!(texts(&sample, OFF_GRID), expected, "one for each wire and symbol");
    let expected =
        [("wire 1", (1_270, 2_541)), ("wire 2", (635, 0)), ("U1.1", (25_401, 109_220)), ("the symbol GND", (0, 635))];
    assert_eq!(places(&sample, OFF_GRID), expected.map(|(item, at)| (vec![item.to_owned()], at)));
}

#[test]
fn t_erc_04_a_pin_that_must_stay_open_may_lie_beside_the_grid() {
    let mut sample = parts(&[("U1", &[("1", "NC", NotConnected), ("2", "A", Free)])]);
    change_symbol(&mut sample, "U1", |symbol| symbol.units[0].pins[0].at = Point::um(0, 100));
    assert_eq!(rules(&sample), [""; 0]);
}

/// Unit A has an output, B an input, C a bidirectional pin and an input, D a supply pin, E and F nothing of these.
fn with_units() -> Sample {
    let mut sample = Sample::new();
    let units: [&[PinOf]; 6] = [
        &[("1", "", Output)],
        &[("2", "", Input)],
        &[("3", "", Bidirectional), ("4", "", Input)],
        &[("5", "", PowerInput), ("6", "", Input)],
        &[("7", "", Passive)],
        &[],
    ];
    add_part(&mut sample, "HEX", &units);
    sample.with("HEX", &["U1"])
}

#[test]
fn t_erc_04_units_without_a_place_are_listed_by_their_most_serious_pins() {
    let mut sample = with_units();
    let place = sample.circuit.components[0].units[0];
    let expected = [
        "error: unit D of U1, which has power inputs, stands on no page",
        "warning: units E and F of U1 stand on no page",
        "warning: units B and C of U1, which have inputs, stand on no page",
    ];
    assert_eq!(texts(&sample, MISSING), expected);
    let items = [&["U1:4"][..], &["U1:5", "U1:6"], &["U1:2", "U1:3"]];
    let items = items.map(|units| units.iter().map(|unit| (*unit).to_owned()).collect::<Vec<_>>());
    assert_eq!(places(&sample, MISSING), items.map(|items| (items, (place.at.x / 1000, place.at.y / 1000))));

    component(&mut sample, "U1").units.extend([2, 4, 5, 6].map(|unit| UnitPlace { unit, ..place }));
    change_symbol(&mut sample, "HEX", |symbol| {
        symbol.units[2].pins.pop();
        symbol.units[2].name = "IO".into();
    });
    let expected = ["warning: unit IO of U1, which has bidirectional pins, stands on no page"];
    assert_eq!(texts(&sample, MISSING), expected);
    component(&mut sample, "U1").units.push(UnitPlace { unit: 3, ..place });
    assert_eq!(texts(&sample, MISSING), [""; 0]);
}

#[test]
fn t_erc_04_a_component_on_no_page_counts_once() {
    let mut sample = with_units().with("R", &["R1"]);
    component(&mut sample, "U1").units.clear();
    component(&mut sample, "R1").units.clear();
    let problems = check(&sample);
    let found: Vec<_> = problems.iter().map(|problem| (problem.rule, problem.text.as_str())).collect();
    let expected =
        [(CircuitRule::MissingPowerPin, "U1 stands on no page"), (CircuitRule::MissingUnit, "R1 stands on no page")];
    assert_eq!(found, expected);
    let resistor = PageItem::Unit { component: sample.id_of("R1"), unit: 1 };
    assert_eq!((&problems[1].items, problems[1].page, problems[1].at), (&vec![resistor], None, Point::ORIGIN));
}

#[test]
fn t_erc_04_a_ground_pin_belongs_on_a_ground_net_like_the_others_of_its_symbol() {
    let pins: &[PinOf] = &[("1", "VSS", PowerInput), ("2", "GND_A", PowerInput), ("3", "VDD", PowerInput)];
    let sample = parts(&[("U1", pins)]).connect("+3V3", &[("U1", "2"), ("U1", "3")]);
    assert_eq!(texts(&sample, GROUND), [""; 0], "no pin is on a ground");
    for ground in ["GND", "agnd", "Earth", "EARTH_1", "VSS", "vssa"] {
        let sample = sample.clone().connect(ground, &[("U1", "1")]);
        let expected = [
            "warning: pin 2 of U1 (GND_A, power input) is on the net +3V3, but the symbol has other pins on a ground net",
        ];
        assert_eq!(texts(&sample, GROUND), expected, "{ground}");
        assert_eq!(places(&sample, GROUND), [(vec!["U1.2".to_owned()], end_of(&sample, "U1", "2"))]);
    }
    for other in ["VSS2", "UNEARTHED", "0V"] {
        assert_eq!(texts(&sample.clone().connect(other, &[("U1", "1")]), GROUND), [""; 0], "{other}");
    }
}
