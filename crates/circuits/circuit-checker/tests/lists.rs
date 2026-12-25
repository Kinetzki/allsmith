//! What holds for the list as a whole: its order, its length, and how it calls things.

mod common;

use std::sync::Arc;

use allsmith_electronics_model::{PinKind::*, testing::Sample, *};
use allsmith_electronics_state::{CircuitRule, Severity};

use common::*;

/// Breaks most of the rules.
fn full_of_mistakes() -> Sample {
    let mut sample = parts(&[
        ("U1", &[("1", "OUT", Output), ("2", "VSS", PowerInput), ("3", "GND", PowerInput), ("4", "NC", NotConnected)]),
        ("U2", &[("1", "OUT", Output), ("2", "IN", Input), ("3", "IO", Unspecified), ("4", "A", Input)]),
    ]);
    add_flag(&mut sample);
    let mut sample = sample
        .connect("X", &[("U1", "1"), ("U2", "1")])
        .connect("GND", &[("U1", "2")])
        .connect("x", &[("U1", "3"), ("U2", "3")])
        .connect("Gnd", &[("U2", "2")]);
    let nc = end_of(&sample, "U1", "4");
    draw(&mut sample, &[(nc, (0, 0)), ((101_600, 0), (101_600, 25_400)), ((88_900, 12_700), (114_300, 12_701))]);
    draw(&mut sample, &[((88_900, 12_700), (114_300, 12_700))]);
    label(&mut sample, "SPARE", (101_600, 12_700));
    label(&mut sample, "ALONE", (0, 200_660));
    supply(&mut sample, "GND", (0, 190_500));
    supply(&mut sample, "+3V3", (12_700, 190_500));
    let both = (25_400, 190_500);
    supply(&mut sample, "GND", both);
    supply(&mut sample, "+3V3", both);
    sample
}

#[test]
fn errors_come_first_and_the_list_is_always_the_same() {
    let sample = full_of_mistakes();
    let problems = check(&sample);
    let order: Vec<_> = problems.iter().map(|problem| (problem.severity, problem.rule)).collect();
    assert!(order.is_sorted(), "{order:?}");
    assert!(order.iter().any(|(severity, _)| *severity == Severity::Warning));
    assert!(problems.iter().all(|problem| problem.note.is_none() && !problem.items.is_empty()));
    let again: Vec<_> = (0..5).map(|_| check(&sample)).collect();
    assert!(again.iter().all(|again| *again == problems));
}

#[test]
fn every_text_is_a_plain_sentence() {
    for problem in check(&full_of_mistakes()) {
        let text = &problem.text;
        assert!(!text.ends_with('.') && !text.contains("  ") && !text.starts_with(char::is_whitespace), "{text}");
    }
}

/// The document allows names of 1,000 characters, and pins without a name.
#[test]
fn long_and_odd_names_do_not_spoil_a_text() {
    let long = "N".repeat(200);
    let cut = format!("{}…", "N".repeat(60));
    let mut sample = parts(&[("U1", &[(&long, &long, Input), ("2", "tab\there", Input), ("3", "~{}", Input)])]);
    component(&mut sample, "U1").reference = long.clone();
    let expected = [
        format!("error: pin {cut} of {cut} (input) is not connected"),
        format!("error: pin 2 of {cut} (tab here, input) is not connected"),
        format!("error: pin 3 of {cut} (input) is not connected"),
    ];
    assert_eq!(texts(&sample, &[CircuitRule::PinNotConnected]), expected);

    let sixty = "N".repeat(60);
    label(&mut sample, &sixty, (0, 0));
    label(&mut sample, &long, (0, 2_540));
    let names = [&sixty, &cut].map(|name| format!("error: the name {name} is not connected to anything"));
    assert_eq!(texts(&sample, &[CircuitRule::LabelDangling]), names);
}

#[test]
fn a_rule_stops_after_500_problems_and_counts_the_rest() {
    let loose = |count: i64| {
        let mut sample = Sample::new();
        let wires: Vec<_> = (0..count).map(|row| ((0, 2_540 * row), (1_270, 2_540 * row))).collect();
        draw(&mut sample, &wires);
        check(&sample)
    };
    let plain = "a wire is not connected to anything";
    assert_eq!(loose(500).last().unwrap().text, plain);
    for (count, more) in [(501, "1"), (1_499, "999"), (1_734, "1,234")] {
        let problems = loose(count);
        assert_eq!(problems.len(), 500);
        assert!(problems[..499].iter().all(|problem| problem.text == plain));
        assert_eq!(problems[499].text, format!("{plain}, and {more} more of this kind"));
    }
}

/// Of many things at one place, not every one is looked at.
#[test]
fn a_crowd_at_one_place_is_judged_like_a_few() {
    let mut flags = Sample::new();
    add_flag(&mut flags);
    (0..4).for_each(|_| supply(&mut flags, "PWR_FLAG", (0, 0)));
    assert_eq!(rules(&flags), ["error pin_not_connected"; 4]);
    (0..4).for_each(|number| label(&mut flags, &format!("N{number}"), (0, 0)));
    let expected = [["error pin_to_pin"; 3], ["warning multiple_net_names"; 3]];
    assert_eq!(rules(&flags), expected.concat(), "the names connect them");

    let mut idle = parts(&[("U1", &[("1", "", NotConnected)])]);
    let first = Arc::clone(&idle.circuit.components[0]);
    (2..=4).for_each(|number| {
        let (id, reference) = (ComponentId::new(), format!("U{number}"));
        idle.circuit.components.push(Arc::new(Component { id, reference, ..Component::clone(&first) }));
    });
    assert_eq!(rules(&idle), [""; 0]);
    let at = end_of(&idle, "U1", "1");
    draw(&mut idle, &[(at, (0, 0))]);
    let expected = [vec!["error wire_dangling"], vec!["warning no_connect_connected"; 4]];
    assert_eq!(rules(&idle), expected.concat());
}

/// Otherwise nobody would see that some of them keep the factory files back.
#[test]
fn warnings_do_not_hide_errors_of_the_same_rule() {
    let mut sample = parts(&[("UNKNOWN", &[("1", "", Unspecified)]), ("OUT", &[("1", "", Output)])]);
    let templates = std::mem::take(&mut sample.circuit.components);
    let mut add = |template: usize, reference: String, net: &str| {
        let pins = [("1".to_owned(), PinUse::net(net.into()))].into();
        let component = Component { id: ComponentId::new(), reference, pins, ..Component::clone(&templates[template]) };
        sample.circuit.components.push(Arc::new(component));
    };
    (0..602).for_each(|number| add(0, format!("U{number}"), "A"));
    (0..3).for_each(|number| add(1, format!("Q{number}"), "B"));
    let problems = check(&sample).into_iter().filter(|problem| problem.rule == CircuitRule::PinToPin);
    let texts: Vec<_> = problems.map(|problem| (problem.severity, problem.text)).collect();
    assert_eq!(texts.len(), 2 + 500);
    assert_eq!(texts[0], (Severity::Error, "the outputs Q0.1 and Q1.1 are on the same net B".into()));
    assert!(texts[501].1.ends_with(", and 101 more of this kind"), "{}", texts[501].1);
}

#[test]
fn a_circuit_without_mistakes_has_no_problems() {
    let mut sample = Sample::new().with("MCU", &["U1"]).with("R", &["R1", "R2"]);
    add_flag(&mut sample);
    let mut sample = sample
        .connect("+3V3", &[("U1", "1"), ("R1", "1"), ("R2", "1")])
        .connect("GND", &[("U1", "2"), ("U1", "5")])
        .connect("SDA", &[("U1", "3"), ("R1", "2")])
        .connect("SCL", &[("U1", "4"), ("R2", "2")]);
    for (net, x) in [("+3V3", 0), ("GND", 25_400)] {
        supply(&mut sample, net, (x, 25_400));
        supply(&mut sample, "PWR_FLAG", (x, 30_480));
        draw(&mut sample, &[((x, 25_400), (x, 30_480))]);
    }
    assert_eq!(rules(&sample), [""; 0]);
    assert_eq!(rules(&Sample::new()), [""; 0]);
}
