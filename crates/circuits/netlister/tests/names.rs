//! The expected names are those that the netlist export of KiCad 10.0.8 gave for the same drawings.

mod common;

use std::sync::Arc;

use allsmith_electronics_model::{testing::Sample, *};

use common::*;

/// Wires from the pins to one place.
fn join(sample: &mut Sample, pins: &[(&str, &str)]) {
    let ends = pins.iter().map(|(reference, number)| (end_of(sample, reference, number), (500_000, 7_000)));
    let wires: Vec<_> = ends.collect();
    draw(sample.page(), &wires);
}

/// Resistors, controllers and a few chips with names of all kinds at their pins.
fn parts() -> Sample {
    let mut sample = Sample::new();
    let chips: [(&str, [&str; 2]); 2] = [("ADC", ["PA0/ADC", "~{RESET}"]), ("NUMBERS", ["1", "two\nlines"])];
    for (chip, names) in chips {
        add_symbol(&mut sample, chip, |symbol| {
            for (pin, name) in symbol.units[0].pins.iter_mut().zip(names) {
                pin.name = name.into();
            }
        });
    }
    let sample = sample.with("R", &["R1", "R2", "R5", "R9", "R10", "X1"]);
    sample.with("MCU", &["U1"]).with("ADC", &["U3"]).with("NUMBERS", &["U4"])
}

#[test]
fn t_net_04_nets_without_a_name_are_called_as_in_kicad() {
    let joined = |pins: &[(&str, &str)]| {
        let mut sample = parts();
        join(&mut sample, pins);
        sample
    };
    let cases = [
        ("pins without a name", joined(&[("R2", "1"), ("R1", "2")]), "Net-(R1-Pad2): R1.2 R2.1"),
        ("a pin with a name", joined(&[("R1", "1"), ("U1", "3")]), "Net-(U1-SDA): U1.3 R1.1"),
        ("a name that two pins have", joined(&[("X1", "1"), ("U1", "5")]), "Net-(U1-GND-Pad5): U1.5 X1.1"),
        ("such a name against that of a pad", joined(&[("R5", "1"), ("U1", "2")]), "Net-(R5-Pad1): R5.1 U1.2"),
        ("numbers are compared as letters", joined(&[("R9", "1"), ("R10", "1")]), "Net-(R10-Pad1): R10.1 R9.1"),
        ("a slash in the name", joined(&[("R1", "1"), ("U3", "1")]), "Net-(U3-PA0/ADC): U3.1 R1.1"),
        ("a line above the name", joined(&[("R1", "1"), ("U3", "2")]), "Net-(U3-~{RESET}): U3.2 R1.1"),
        ("a name like the number", joined(&[("X1", "1"), ("U4", "1")]), "Net-(U4-Pad1): U4.1 X1.1"),
        ("a name of two lines", joined(&[("X1", "1"), ("U4", "2")]), "Net-(U4-twolines): U4.2 X1.1"),
        ("a single pin", joined(&[("R1", "1")]), "unconnected-(R1-Pad1): R1.1"),
        ("a single pin with a name", joined(&[("U1", "4")]), "unconnected-(U1-SCL-Pad4): U1.4"),
    ];
    for (case, sample, expected) in cases {
        assert_eq!(listed(&sample), [expected], "{case}");
        assert_eq!(listed(&sample), [expected], "{case}, the second time");
        assert!(!nets(&sample).nets()[0].is_named, "{case}");
    }
}

#[test]
fn t_net_04_marks_do_not_name_a_net_but_belong_to_it() {
    let mut sample = Sample::new().with("R", &["R1", "R2", "R3"]);
    add_symbol(&mut sample, "PWR_FLAG", |symbol| {
        symbol.kind = SymbolKind::Supply;
        symbol.units[0].pins.truncate(1);
        symbol.units[0].pins[0].kind = PinKind::PowerOutput;
        symbol.units[0].pins[0].at = Point::ORIGIN;
    });
    let flag = sample.symbol("PWR_FLAG").id;
    let ends = ["R1", "R2"].map(|reference| end_of(&sample, reference, "1"));
    supply(sample.page(), flag, "PWR_FLAG", ends[0]);
    assert_eq!(listed(&sample), ["Net-(R1-Pad1): R1.1"]);
    supply(sample.page(), flag, "PWR_FLAG", ends[1]);
    assert_eq!(listed(&sample), ["Net-(R1-Pad1): R1.1", "Net-(R2-Pad1): R2.1"]);
}

#[test]
fn t_net_04_a_pin_that_is_open_on_purpose_shows_in_the_name() {
    let mut sample = parts();
    component(&mut sample, "R2").pins.insert("1".into(), PinUse::Unused);
    assert!(listed(&sample).is_empty());
    join(&mut sample, &[("R1", "1"), ("R2", "1")]);
    assert_eq!(listed(&sample), ["unconnected-(R1-Pad1): R1.1 R2.1"]);
}

#[test]
fn t_net_04_components_that_are_not_on_the_board_name_a_net_last() {
    let mut sample = parts();
    component(&mut sample, "R1").presence.on_board = false;
    join(&mut sample, &[("R1", "1"), ("R2", "1")]);
    assert_eq!(listed(&sample), ["Net-(R2-Pad1): R2.1 R1.1"]);
}

#[test]
fn t_net_04_names_stay_apart_in_odd_circuits() {
    let mut sample = Sample::new().with("R", &["R1", "R1", "R1", "R2"]).connect("Net-(R1-Pad1)", &[("R2", "2")]);
    let ends: Vec<_> = (1..4).map(|column| (25_400 * column, 105_410)).collect();
    draw(sample.page(), &ends.iter().map(|(x, y)| ((*x, *y), (*x, y + 5_080))).collect::<Vec<_>>());
    label(sample.page(), "unconnected-(R1-Pad1)_1", (0, 0));

    let netlist = nets(&sample);
    let mut names: Vec<_> = netlist.nets().iter().map(|net| net.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "Net-(R1-Pad1)",
            "unconnected-(R1-Pad1)",
            "unconnected-(R1-Pad1)_1",
            "unconnected-(R1-Pad1)_2",
            "unconnected-(R1-Pad1)_3"
        ]
    );
    names.dedup();
    assert_eq!(names.len(), 5);
    for component in &sample.circuit.components[..3] {
        assert_eq!(netlist.net_at(component.id, "1").map(|net| net.pins.len()), Some(1));
    }
    assert!(netlist.net(&"unconnected-(R1-Pad1)_1".into()).is_some_and(|net| net.is_named && net.pins.is_empty()));

    let mut joined = Sample::new().with("R", &["R1", "R2", "R3"]).connect("Net-(R1-Pad1)", &[("R3", "2")]);
    join(&mut joined, &[("R1", "1"), ("R2", "1")]);
    assert_eq!(listed(&joined), ["Net-(R1-Pad1): R3.2", "Net-(R1-Pad1)_1: R1.1 R2.1"]);
}

#[test]
fn t_net_04_the_order_of_the_lists_does_not_matter() {
    let mut sample = parts().connect("GND", &[("U1", "2"), ("U1", "5"), ("R9", "2")]).connect("SDA", &[("R2", "2")]);
    let mut page = Page::new(PageId::new(), "Page 2");
    component(&mut sample, "R5").units[0].page = page.id;
    component(&mut sample, "X1").units[0].page = page.id;
    label(&mut page, "SDA", end_of(&sample, "R5", "1"));
    label(&mut page, "SCL", end_of(&sample, "R5", "1"));
    draw(&mut page, &[(end_of(&sample, "R5", "2"), end_of(&sample, "X1", "2"))]);
    sample.circuit.pages.push(Arc::new(page));
    join(&mut sample, &[("R1", "1"), ("U1", "3"), ("U3", "1"), ("R10", "1")]);
    let gnd = sample.symbol("GND").id;
    let place = end_of(&sample, "R10", "2");
    supply(sample.page(), gnd, "GND", place);
    label(sample.page(), "0V", place);

    let mut turned = sample.clone();
    turned.circuit.pages.reverse();
    turned.circuit.components.reverse();
    for page in &mut turned.circuit.pages {
        let page = Arc::make_mut(page);
        page.wires.reverse();
        page.labels.reverse();
        page.supplies.reverse();
    }
    for symbol in &mut turned.symbols {
        Arc::make_mut(symbol).units[0].pins.reverse();
    }
    let (netlist, other) = (nets(&sample), nets(&turned));
    assert_eq!(netlist.nets(), other.nets());
    assert_eq!(netlist.meetings, other.meetings);
    assert_eq!(netlist.dots, other.dots);
    assert_eq!(
        lines(&sample, &netlist),
        [
            "GND: R10.2 R9.2 U1.2 U1.5",
            "Net-(R5-Pad2): R5.2 X1.2",
            "Net-(U1-SDA): U1.3 R1.1 R10.1 U3.1",
            "SCL: R2.2 R5.1"
        ]
    );
    assert_eq!(netlist.meetings.len(), 2);
}
