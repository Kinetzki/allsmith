mod common;

use std::sync::Arc;

use allsmith_electronics_model::{testing::Sample, *};

use common::*;

/// Where pin 1 of the first two components of a sample ends.
const R1: At = (25_400, 105_410);
const R2: At = (50_800, 105_410);

#[test]
fn t_net_01_ends_connect_and_crossings_do_not() {
    let with_wires = |wires: &[(At, At)]| {
        let mut sample = Sample::new().with("R", &["R1", "R2"]);
        draw(sample.page(), wires);
        listed(&sample)
    };
    let connected: &[&str] = &["Net-(R1-Pad1): R1.1 R2.1"];
    let apart: &[&str] = &["unconnected-(R1-Pad1): R1.1", "unconnected-(R2-Pad1): R2.1"];
    let above = (25_400, 120_000);
    let crossing = [(R1, above), ((10_000, 110_000), (50_800, 110_000)), ((50_800, 110_000), R2)];
    let cases = [
        ("an end on a pin", with_wires(&[(R1, R2)]), connected),
        ("an end on the middle of a wire", with_wires(&[(R1, above), ((25_400, 110_000), R2)]), connected),
        ("a pin on the middle of a wire", with_wires(&[((10_000, 105_410), (60_000, 105_410))]), connected),
        ("a crossing", with_wires(&crossing), apart),
        ("two ends", with_wires(&[(R1, (38_100, 120_000)), (R2, (38_100, 120_000))]), connected),
        ("two ends beside each other", with_wires(&[(R1, (38_100, 120_000)), (R2, (38_100, 120_001))]), apart),
        ("one wire on another", with_wires(&[(R1, (40_000, 105_410)), ((30_000, 105_410), R2)]), connected),
        ("one wire behind another", with_wires(&[(R1, (40_000, 105_410)), ((40_001, 105_410), R2)]), apart),
        ("nothing", with_wires(&[]), &[]),
    ];
    for (case, found, expected) in cases {
        assert_eq!(found, *expected, "{case}");
    }
}

#[test]
fn t_net_01_wires_of_any_angle_connect_to_the_nanometre() {
    let start = point(R1);
    let slope = Point::nm(3_000_001, 7_000_003);
    let middle = start + slope;
    for (beside, is_connected) in [(Point::ORIGIN, true), (Point::nm(1, 0), false), (Point::nm(0, -1), false)] {
        let mut sample = Sample::new().with("R", &["R1", "R2"]);
        let wire = |from, to| Arc::new(Wire { id: WireId::new(), from, to });
        sample.page().wires = vec![wire(start, middle + slope), wire(point(R2), middle + beside)];
        assert_eq!(nets(&sample).nets().len() == 1, is_connected, "{beside:?}");
    }
}

#[test]
fn t_net_01_pins_on_top_of_each_other_connect() {
    let mut sample = Sample::new().with("R", &["R1", "R2", "R3"]);
    let at = sample.circuit.components[0].units[0].at;
    component(&mut sample, "R2").units[0].at = at + Point::um(0, 7620);
    assert_eq!(listed(&sample), ["Net-(R1-Pad1): R1.1 R2.2"]);
}

#[test]
fn t_net_01_a_pin_that_must_stay_unconnected_connects_with_nothing() {
    let mut sample = Sample::new().with("R", &["R1"]);
    add_symbol(&mut sample, "NC", |symbol| symbol.units[0].pins[0].kind = PinKind::NotConnected);
    let mut sample = sample.with("NC", &["U1"]).connect("GND", &[("U1", "1")]);
    draw(sample.page(), &[(R1, (50_800, 107_950))]);
    assert_eq!(listed(&sample), ["GND: R1.1"], "the wire with the name is still there");
}

#[test]
fn t_net_02_the_same_name_is_one_net() {
    let two_pages = || {
        let mut sample = Sample::new().with("R", &["R1", "R2"]);
        let page = Page::new(PageId::new(), "Page 2");
        component(&mut sample, "R2").units[0].page = page.id;
        sample.circuit.pages.push(Arc::new(page));
        sample
    };

    let mut labels = two_pages();
    label(labels.page(), "SDA", R1);
    label(Arc::make_mut(&mut labels.circuit.pages[1]), "SDA", R2);
    assert_eq!(listed(&labels), ["SDA: R1.1 R2.1"]);

    let mut wire_and_label = Sample::new().with("R", &["R1", "R2"]).connect("SDA", &[("R1", "1")]);
    draw(wire_and_label.page(), &[(R2, (50_800, 110_000))]);
    label(wire_and_label.page(), "SDA", (50_800, 108_000));
    assert_eq!(listed(&wire_and_label), ["SDA: R1.1 R2.1"]);

    let mut supplies = two_pages().connect("GND", &[("R1", "2")]);
    let gnd = supplies.symbol("GND").id;
    supply(Arc::make_mut(&mut supplies.circuit.pages[1]), gnd, "GND", R2);
    assert_eq!(listed(&supplies), ["GND: R1.2 R2.1"]);

    let other_letters = Sample::new().with("R", &["R1", "R2"]).connect("SDA", &[("R1", "1")]);
    let other_letters = other_letters.connect("sda", &[("R2", "1")]);
    assert_eq!(listed(&other_letters), ["SDA: R1.1", "sda: R2.1"]);
}

#[test]
fn t_net_02_the_short_wire_of_a_name_connects_like_a_drawn_one() {
    let end = (50_800, 107_950);
    for (case, wire) in [
        ("its end", (R1, end)),
        ("its middle", (R1, (50_800, 106_000))),
        ("its end on a wire", ((25_400, 107_950), (60_000, 107_950))),
    ] {
        let mut sample = Sample::new().with("R", &["R1", "R2"]).connect("SDA", &[("R2", "1")]);
        draw(sample.page(), &[wire, (R1, (25_400, 107_950))]);
        assert_eq!(listed(&sample), ["SDA: R1.1 R2.1"], "{case}");
    }
}

#[test]
fn t_net_03_names_that_meet_are_reported_with_their_place() {
    let wire = (R1, (45_720, 105_410));
    let (near, far) = ((30_480, 105_410), (45_720, 105_410));

    let mut labels = Sample::new().with("R", &["R1"]);
    draw(labels.page(), &[wire]);
    label(labels.page(), "SDA", near);
    label(labels.page(), "SCL", far);
    let page = labels.circuit.pages[0].id;
    let netlist = nets(&labels);
    assert_eq!(lines(&labels, &netlist), ["SCL: R1.1"]);
    let [meeting] = &netlist.meetings[..] else { panic!("{:?}", netlist.meetings) };
    assert_eq!((meeting.names.clone(), meeting.page, meeting.at), (["SCL".into(), "SDA".into()], page, point(near)));

    let mut with_supply = Sample::new().with("R", &["R1"]);
    let gnd = with_supply.symbol("GND").id;
    draw(with_supply.page(), &[wire]);
    label(with_supply.page(), "A", near);
    supply(with_supply.page(), gnd, "GND", far);
    let netlist = nets(&with_supply);
    assert_eq!(lines(&with_supply, &netlist), ["GND: R1.1"]);
    let [meeting] = &netlist.meetings[..] else { panic!("{:?}", netlist.meetings) };
    assert_eq!((meeting.names.clone(), meeting.at), (["GND".into(), "A".into()], point(near)));
}

/// Whoever draws a wire between two such pins has to hear that it joins two nets.
#[test]
fn t_net_03_names_that_stand_only_at_pins_meet_as_well() {
    let sample = Sample::new().with("R", &["R1", "R2"]);
    let mut wire = sample.connect("SDA", &[("R1", "1")]).connect("SCL", &[("R2", "1")]);
    let mut touching = wire.clone();
    draw(wire.page(), &[(R1, R2)]);
    let second = component(&mut touching, "R2");
    second.units[0].at = point((25_400, 101_600));
    second.pins.insert("1".into(), PinUse::Net { net: "SCL".into(), length: Length::from_um(5_080) });
    for sample in [wire, touching] {
        let netlist = nets(&sample);
        assert!(lines(&sample, &netlist).contains(&"SCL: R1.1 R2.1".to_owned()), "{:?}", lines(&sample, &netlist));
        let [meeting] = &netlist.meetings[..] else { panic!("{:?}", netlist.meetings) };
        assert_eq!((meeting.names.clone(), meeting.at), (["SCL".into(), "SDA".into()], point((25_400, 107_950))));
    }
}

#[test]
fn t_net_03_only_wires_let_names_meet() {
    let mut sample = Sample::new().with("R", &["R1", "R2"]);
    sample = sample.connect("SDA", &[("R1", "1")]).connect("SCL", &[("R2", "1")]);
    assert!(nets(&sample).meetings.is_empty());

    draw(sample.page(), &[(R1, R2)]);
    label(sample.page(), "SDA", (80_000, 20_000));
    label(sample.page(), "SCL", (80_000, 20_000));
    label(sample.page(), "SCL", (90_000, 20_000));
    let netlist = nets(&sample);
    assert_eq!(lines(&sample, &netlist), ["SCL: R1.1 R2.1"]);
    let places: Vec<_> = netlist.meetings.iter().map(|meeting| (meeting.names[1].as_str(), meeting.at)).collect();
    assert_eq!(places, [("SDA", point((25_400, 107_950))), ("SDA", point((80_000, 20_000)))]);
}

#[test]
fn t_net_03_a_name_like_that_of_a_pad_gives_way() {
    let mut sample = Sample::new().with("R", &["R1"]);
    label(sample.page(), "Net-(x-Pad1)", R1);
    label(sample.page(), "ZZ", R1);
    assert_eq!(listed(&sample), ["ZZ: R1.1"]);
}
