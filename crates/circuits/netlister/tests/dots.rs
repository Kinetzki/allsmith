mod common;

use allsmith_electronics_model::{testing::Sample, *};

use common::*;

const PIN: At = (25_400, 105_410);
const RIGHT: At = (30_480, 105_410);
const LEFT: At = (20_320, 105_410);
const UP: At = (25_400, 110_490);

/// The dots on a page with one resistor, whose pin 1 ends at `PIN`.
fn dots(wires: &[(At, At)], labels: &[At]) -> Vec<Point> {
    let mut sample = Sample::new().with("R", &["R1"]);
    draw(sample.page(), wires);
    for at in labels {
        label(sample.page(), "SDA", *at);
    }
    let netlist = nets(&sample);
    netlist.dots.get(&sample.circuit.pages[0].id).cloned().unwrap_or_default()
}

#[test]
fn dots_stand_where_more_than_two_wires_and_pins_come_together() {
    let free = (60_960, 50_800);
    let around = |x: i64, y: i64| (free, (free.0 + x, free.1 + y));
    let cross = [around(5_080, 0), around(-5_080, 0), around(0, 5_080), around(0, -5_080)];
    let through = ((free.0 - 5_080, free.1), (free.0 + 5_080, free.1));
    let upright = ((free.0, free.1 - 5_080), (free.0, free.1 + 5_080));
    let cases = [
        ("one wire at a pin", dots(&[(PIN, RIGHT)], &[]), vec![]),
        ("two wires at a pin", dots(&[(PIN, RIGHT), (PIN, UP)], &[]), vec![PIN]),
        ("two wires in one line at a pin", dots(&[(PIN, RIGHT), (LEFT, PIN)], &[]), vec![PIN]),
        ("a pin on the middle of a wire", dots(&[(LEFT, RIGHT)], &[]), vec![PIN]),
        ("a wire twice", dots(&[(PIN, RIGHT), (PIN, RIGHT)], &[]), vec![]),
        ("a longer wire over a shorter one", dots(&[(PIN, RIGHT), (PIN, (40_640, 105_410))], &[]), vec![]),
        ("a wire without a length", dots(&[(PIN, RIGHT), (PIN, PIN)], &[]), vec![]),
        ("a corner", dots(&cross[1..3], &[]), vec![]),
        ("two wires in one line", dots(&cross[..2], &[]), vec![]),
        ("three wires", dots(&cross[..3], &[]), vec![free]),
        ("four wires", dots(&cross, &[]), vec![free]),
        ("an end on the middle of a wire", dots(&[through, cross[2]], &[]), vec![free]),
        ("a crossing", dots(&[through, upright], &[]), vec![]),
        ("a name on the middle of a wire", dots(&[through], &[free]), vec![]),
        ("a name on a crossing, which connects both", dots(&[through, upright], &[free]), vec![free]),
        ("a slanted wire", dots(&[through, (free, (70_000, 60_000))], &[]), vec![free]),
    ];
    for (case, found, expected) in cases {
        assert_eq!(found, expected.into_iter().map(point).collect::<Vec<_>>(), "{case}");
    }
}

#[test]
fn short_wires_with_names_count_for_dots() {
    let mut sample = Sample::new().with("R", &["R1", "R2"]).connect("SDA", &[("R1", "1")]);
    assert!(nets(&sample).dots.is_empty());

    draw(sample.page(), &[(PIN, RIGHT), ((20_320, 107_950), (30_480, 107_950))]);
    let page = sample.circuit.pages[0].id;
    let dots = nets(&sample).dots;
    assert_eq!(dots, [(page, vec![point(PIN), point((25_400, 107_950))])].into(), "at the pin and at the name");
}

#[test]
fn several_pins_of_one_symbol_count_once_for_dots() {
    let mut sample = Sample::new();
    add_symbol(&mut sample, "STACK", |symbol| symbol.units[0].pins[1].at = symbol.units[0].pins[0].at);
    let mut sample = sample.with("STACK", &["U1", "U2", "U3"]);
    draw(sample.page(), &[(PIN, RIGHT)]);
    assert!(nets(&sample).dots.is_empty());

    let place = sample.circuit.components[0].units[0];
    component(&mut sample, "U2").units[0] = place;
    assert_eq!(nets(&sample).dots.len(), 1, "two symbols and a wire");
    sample.page().wires.clear();
    assert!(nets(&sample).dots.is_empty(), "two symbols");
    let gnd = sample.symbol("GND").id;
    supply(sample.page(), gnd, "GND", PIN);
    assert_eq!(nets(&sample).dots.len(), 1, "two symbols and a supply symbol");
}
