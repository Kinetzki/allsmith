//! T-ERC-04: net names that lead nowhere, that were probably meant to be one, or that meet on one net.

mod common;

use allsmith_electronics_model::{PinKind::*, testing::Sample, *};
use allsmith_electronics_state::CircuitRule;

use common::*;

const LOOSE: &[CircuitRule] = &[CircuitRule::LabelDangling];
const SINGLE: &[CircuitRule] = &[CircuitRule::IsolatedPinLabel];
const SIMILAR: &[CircuitRule] =
    &[CircuitRule::SimilarLabels, CircuitRule::SimilarPower, CircuitRule::SimilarLabelAndPower];
const SEVERAL: &[CircuitRule] = &[CircuitRule::MultipleNetNames];
const CROSSING: &[CircuitRule] = &[CircuitRule::LabelMultipleWires];

const FREE: At = (50_800, 50_800);

/// A resistor with SDA at both ends, so that the name itself is no mistake.
fn with_sda() -> Sample {
    Sample::new().with("R", &["R1"]).connect("SDA", &[("R1", "1"), ("R1", "2")])
}

#[test]
fn t_erc_04_a_name_that_touches_nothing_is_an_error() {
    let mut sample = with_sda();
    label(&mut sample, "SDA", FREE);
    label(&mut sample, "SCL", FREE);
    let expected =
        ["error: the name SDA is not connected to anything", "error: the name SCL is not connected to anything"];
    assert_eq!(texts(&sample, LOOSE), expected, "one that lies on another touches nothing either");
    assert_eq!(places(&sample, LOOSE), [(vec!["SDA".to_owned()], FREE), (vec!["SCL".into()], FREE)]);
}

#[test]
fn t_erc_04_a_name_is_connected_with_whatever_ends_or_passes_there() {
    let (left, right, below) = ((40_640, 50_800), (60_960, 50_800), (50_800, 40_640));
    let touches = |stand: &dyn Fn(&mut Sample)| {
        let mut sample = with_sda();
        label(&mut sample, "SDA", FREE);
        stand(&mut sample);
        texts(&sample, LOOSE).is_empty()
    };
    assert!(touches(&|sample| draw(sample, &[(FREE, right)])), "the end of a wire");
    assert!(touches(&|sample| draw(sample, &[(left, right)])), "the middle of a level wire");
    assert!(touches(&|sample| draw(sample, &[(below, (50_800, 60_960))])), "the middle of an upright wire");
    assert!(touches(&|sample| draw(sample, &[((40_640, 40_640), (60_960, 60_960))])), "the middle of a slanted wire");
    assert!(!touches(&|sample| draw(sample, &[(left, below)])), "a wire that passes beside it");
    assert!(!touches(&|sample| draw(sample, &[(left, (45_720, 50_800)), (right, (53_340, 50_800))])), "a gap");
    assert!(touches(&|sample| supply(sample, "GND", FREE)), "a supply symbol");
    let pin_there = |sample: &mut Sample| {
        let mut other = sample.component("R", "R2");
        other.units[0].at = Point::um(FREE.0, FREE.1 - 3_810);
        sample.circuit.components.push(other.into());
    };
    assert!(touches(&pin_there), "a pin");
}

#[test]
fn t_erc_04_a_name_on_wires_without_a_pin_leads_nowhere() {
    let mut sample = Sample::new();
    draw(&mut sample, &[(FREE, (60_960, 50_800)), ((50_800, 76_200), (60_960, 76_200))]);
    label(&mut sample, "SDA", FREE);
    label(&mut sample, "SDA", (55_880, 76_200));
    assert_eq!(texts(&sample, LOOSE), ["error: the name SDA leads to no pin"], "once for the whole net");
    assert_eq!(places(&sample, LOOSE), [(vec!["SDA".to_owned()], FREE)]);

    supply(&mut sample, "GND", (60_960, 76_200));
    assert_eq!(texts(&sample, LOOSE), [""; 0], "it names the supply GND");
}

#[test]
fn t_erc_04_a_name_that_is_used_once_is_a_warning() {
    let mut sample = parts(&[("U1", &[("3", "TX", Output), ("4", "RX", Input)])]).connect("TXD", &[("U1", "3")]);
    let end = end_of(&sample, "U1", "4");
    label(&mut sample, "RXD", end);
    let expected = [
        "warning: the name RXD leads only to pin 4 of U1 (RX, input)",
        "warning: the name TXD leads only to pin 3 of U1 (TX, output)",
    ];
    assert_eq!(texts(&sample, SINGLE), expected);
    let items = [vec!["RXD".to_owned(), "U1.4".into()], vec!["U1.3".into()]];
    assert_eq!(places(&sample, SINGLE), items.into_iter().zip([end, end_of(&sample, "U1", "3")]).collect::<Vec<_>>());

    label(&mut sample, "TXD", (0, 0));
    assert_eq!(texts(&sample, SINGLE).len(), 2, "a name that touches nothing adds no pin");
    let sample = sample.with("R", &["R1"]).connect("TXD", &[("R1", "1")]).connect("RXD", &[("R1", "2")]);
    assert_eq!(texts(&sample, SINGLE), [""; 0]);
}

/// As in KiCad: somebody who marks the pin wants the name for the board only.
#[test]
fn t_erc_04_a_name_at_an_unused_pin_is_fine() {
    let mut sample = parts(&[("U1", &[("3", "TX", Output)])]);
    let end = end_of(&sample, "U1", "3");
    label(&mut sample, "TXD", end);
    unused(&mut sample, &[("U1", "3")]);
    assert_eq!(rules(&sample), [""; 0]);
}

#[test]
fn t_erc_04_names_that_differ_only_in_case_are_a_warning() {
    let mut sample = Sample::new().with("R", &["R1", "R2", "R3"]);
    sample = sample.connect("Sda", &[("R1", "1"), ("R2", "1")]).connect("SDA", &[("R1", "2"), ("R2", "2")]);
    sample = sample.connect("sDA", &[("R3", "1"), ("R3", "2")]);
    let expected = [
        "warning: the net names SDA and Sda differ only in upper and lower case",
        "warning: the net names sDA and Sda differ only in upper and lower case",
    ];
    assert_eq!(texts(&sample, SIMILAR), expected, "not once for each place where they stand");
    let items = [("R1.2", "R1.1"), ("R3.1", "R1.1")].map(|(a, b)| vec![a.to_owned(), b.to_owned()]);
    let ends = [("R1", "2"), ("R3", "1")].map(|(part, pin)| end_of(&sample, part, pin));
    assert_eq!(places(&sample, SIMILAR), items.into_iter().zip(ends).collect::<Vec<_>>());
}

#[test]
fn t_erc_04_similar_names_have_their_own_rules_for_supplies() {
    let mut sample = Sample::new().with("R", &["R1", "R2"]).connect("gnd", &[("R1", "1"), ("R1", "2")]);
    supply(&mut sample, "GND", (50_800, 105_410));
    assert_eq!(rules_among(&sample, SIMILAR), ["similar_label_and_power"]);

    let mut hidden = parts(&[("U1", &[("8", "Gnd", PowerInput)])]);
    change_symbol(&mut hidden, "U1", |symbol| symbol.units[0].pins[0].hidden = true);
    supply(&mut hidden, "GND", FREE);
    assert_eq!(rules_among(&hidden, SIMILAR), ["similar_power"]);
    assert_eq!(rules_among(&with_sda().connect("sda", &[("R1", "2")]), SIMILAR), ["similar_labels"]);
}

fn rules_among(sample: &Sample, rules: &[CircuitRule]) -> Vec<&'static str> {
    check(sample)
        .into_iter()
        .map(|problem| problem.rule)
        .filter(|rule| rules.contains(rule))
        .map(CircuitRule::key)
        .collect()
}

#[test]
fn t_erc_04_a_net_with_several_names_lists_each_further_one() {
    let mut sample = Sample::new().with("R", &["R1", "R2"]).connect("SDA", &[("R1", "1")]);
    let (first, second) = (end_of(&sample, "R1", "1"), end_of(&sample, "R2", "1"));
    draw(&mut sample, &[(first, second)]);
    assert_eq!(texts(&sample, SEVERAL), [""; 0]);

    label(&mut sample, "DATA", second);
    label(&mut sample, "SCL", (38_100, second.1));
    let mut expected = [
        (
            "warning: the net DATA is also called SCL".to_owned(),
            (vec!["SCL".to_owned(), "DATA".into()], (38_100, second.1)),
        ),
        (
            "warning: the net DATA is also called SDA".into(),
            (vec!["R1.1".into(), "DATA".into()], (first.0, first.1 + 2_540)),
        ),
    ];
    let mut found: Vec<_> = texts(&sample, SEVERAL).into_iter().zip(places(&sample, SEVERAL)).collect();
    found.sort();
    expected.sort();
    assert_eq!(found, expected);

    let end = end_of(&sample, "R2", "2");
    label(&mut sample, "SCL", end);
    label(&mut sample, "DATA", end);
    assert_eq!(texts(&sample, SEVERAL).len(), 2, "the same two names meet again");
}

#[test]
fn t_erc_04_a_supply_gives_its_name_to_the_net() {
    let mut sample = Sample::new().with("R", &["R1"]);
    let end = end_of(&sample, "R1", "1");
    label(&mut sample, "AGND", end);
    supply(&mut sample, "GND", end);
    assert_eq!(texts(&sample, SEVERAL), ["warning: the net GND is also called AGND"]);
    assert_eq!(places(&sample, SEVERAL), [(vec!["AGND".to_owned(), "the symbol GND".into()], end)]);
}

#[test]
fn t_erc_04_a_name_on_a_crossing_joins_the_wires() {
    let level = ((40_640, 50_800), (60_960, 50_800));
    let upright = ((50_800, 40_640), (50_800, 60_960));
    let mut sample = Sample::new();
    draw(&mut sample, &[level, upright]);
    label(&mut sample, "SDA", FREE);
    let expected = ["warning: the name SDA stands where wires cross, and connects them"];
    assert_eq!(texts(&sample, CROSSING), expected);
    let (mut items, at) = places(&sample, CROSSING).remove(0);
    items[1..].sort();
    assert_eq!((items, at), (vec!["SDA".to_owned(), "wire 0".into(), "wire 1".into()], FREE));

    for wires in [vec![level], vec![level, (FREE, upright.1)], vec![level, level]] {
        sample.page().wires.clear();
        draw(&mut sample, &wires);
        assert_eq!(texts(&sample, CROSSING), [""; 0], "{wires:?}");
    }
}
