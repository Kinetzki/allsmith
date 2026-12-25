mod common;

use std::sync::Arc;

use allsmith_electronics_model::{testing::Sample, *};

use common::*;

/// Two amplifiers with an output each and a supply pin that both units show, and a third unit with the other supply
/// pin, which is hidden.
fn amplifiers() -> Sample {
    let mut sample = Sample::new().with("R", &["R1", "R2"]);
    add_symbol(&mut sample, "DUAL", |symbol| {
        let drawn = symbol.units[0].clone();
        let unit = |pins: [(&str, &str, PinKind); 2]| {
            let mut unit = drawn.clone();
            for (pin, (number, name, kind)) in unit.pins.iter_mut().zip(pins) {
                (pin.number, pin.name, pin.kind) = (number.into(), name.into(), kind);
            }
            unit
        };
        let output = PinKind::Output;
        let mut third = unit([("8", "V+", PinKind::PowerInput), ("9", "V-", PinKind::PowerInput)]);
        third.pins[0].hidden = true;
        symbol.units = vec![
            unit([("1", "OUT", output), ("4", "", output)]),
            unit([("7", "OUT", output), ("4", "", output)]),
            third,
        ];
    });
    let mut sample = sample.with("DUAL", &["U1"]);
    let page = sample.circuit.pages[0].id;
    let template = component(&mut sample, "U1").units[0];
    let place = |unit, x| UnitPlace { unit, page, at: point((x, 50_800)), ..template };
    component(&mut sample, "U1").units = vec![place(1, 25_400), place(2, 50_800)];
    sample
}

const OUT_A: At = (25_400, 54_610);
const OUT_B: At = (50_800, 54_610);
const SUPPLY_A: At = (25_400, 46_990);
const SUPPLY_B: At = (50_800, 46_990);
const R1_1: At = (25_400, 105_410);
const R1_2: At = (25_400, 97_790);
const R2_2: At = (50_800, 97_790);

#[test]
fn t_net_05_the_pins_of_all_units_count_for_one_component() {
    let mut sample = amplifiers();
    let u1 = sample.id_of("U1");
    draw(sample.page(), &[(OUT_A, R1_2), (OUT_B, R2_2)]);
    label(sample.page(), "VEE", SUPPLY_A);
    label(sample.page(), "VEE", SUPPLY_B);
    let netlist = nets(&sample);
    assert_eq!(
        lines(&sample, &netlist),
        ["Net-(U1A-OUT): U1.1 R1.2", "Net-(U1B-OUT): U1.7 R2.2", "V+: U1.8", "VEE: U1.4"]
    );
    assert_eq!(netlist.net_at(u1, "7").unwrap().name, "Net-(U1B-OUT)".into());

    let symbol = sample.symbols.iter_mut().find(|symbol| symbol.name == "DUAL").unwrap();
    Arc::make_mut(symbol).units[1].name = "right".into();
    assert_eq!(lines(&sample, &nets(&sample))[1], "Net-(U1right-OUT): U1.7 R2.2");
}

#[test]
fn t_net_05_a_pin_of_several_units_belongs_to_one_net() {
    let mut sample = amplifiers();
    let (corner, below) = ((10_000, 40_000), (25_400, 40_000));
    draw(sample.page(), &[(R1_1, corner), (corner, below), (below, SUPPLY_A), (SUPPLY_B, (50_800, 40_000))]);
    assert_eq!(listed(&sample), ["Net-(R1-Pad1): R1.1 U1.4", "V+: U1.8"]);
    label(sample.page(), "VEE", SUPPLY_B);
    assert_eq!(listed(&sample), ["Net-(R1-Pad1): R1.1", "V+: U1.8", "VEE: U1.4"], "a given name comes first");
}

/// The pins that several nets claim, such as `U1.4: GND and VEE at (25400, 46990)`.
fn split_pins(sample: &Sample) -> Vec<String> {
    let netlist = nets(sample);
    let split_pins = netlist.split_pins.iter().map(|split| {
        let component = sample.circuit.component(split.pin.component).unwrap();
        let page = sample.circuit.pages.iter().position(|page| page.id == split.page).unwrap() + 1;
        let ([first, other], at) = (&split.nets, (split.at.x / 1000, split.at.y / 1000));
        assert!(netlist.net(first).unwrap().pins.contains(&split.pin) && netlist.net(other).is_some());
        format!("{}.{}: {first} and {other} on page {page} at {at:?}", component.reference, split.pin.number)
    });
    split_pins.collect()
}

#[test]
fn t_net_05_a_pin_that_leads_to_several_nets_is_noted_for_each_further_one() {
    let mut named = amplifiers();
    label(named.page(), "VEE", SUPPLY_A);
    label(named.page(), "GND", SUPPLY_B);
    assert_eq!(split_pins(&named), ["U1.4: GND and VEE on page 1 at (25400, 46990)"]);
    assert!(nets(&named).meetings.is_empty(), "nothing joins the two names");

    let mut automatic = amplifiers();
    draw(automatic.page(), &[(SUPPLY_B, (60_000, 46_990)), ((60_000, 46_990), R2_2)]);
    label(automatic.page(), "VEE", SUPPLY_A);
    assert_eq!(split_pins(&automatic), ["U1.4: VEE and Net-(R2-Pad2) on page 1 at (50800, 46990)"]);

    let mut three = amplifiers();
    let template = component(&mut three, "U1").units[0];
    let symbol = three.symbols.iter_mut().find(|symbol| symbol.name == "DUAL").unwrap();
    let units = &mut Arc::make_mut(symbol).units;
    units.extend([units[0].clone(), units[0].clone()]);
    let page = Page::new(PageId::new(), "Page 2");
    let place = |unit, x| UnitPlace { unit, page: page.id, at: point((x, 50_800)), ..template };
    component(&mut three, "U1").units.extend([place(4, 25_400), place(5, 50_800)]);
    three.circuit.pages.push(page.into());
    label(three.page(), "A", SUPPLY_A);
    label(three.page(), "B", SUPPLY_B);
    let second_page = Arc::make_mut(&mut three.circuit.pages[1]);
    label(second_page, "B", SUPPLY_A);
    label(second_page, "C", SUPPLY_B);
    let noted = split_pins(&three);
    assert_eq!(noted.len(), 2, "one for B, which has two of the places: {noted:?}");
    assert!(noted[0].starts_with("U1.4: A and B on page "), "{noted:?}");
    assert_eq!(noted[1], "U1.4: A and C on page 2 at (50800, 46990)");
}

#[test]
fn t_net_05_places_that_lead_to_no_other_net_are_not_noted() {
    let mut same = amplifiers();
    label(same.page(), "VEE", SUPPLY_A);
    label(same.page(), "VEE", SUPPLY_B);
    assert!(split_pins(&same).is_empty(), "the same net twice");

    let mut open = amplifiers();
    label(open.page(), "VEE", SUPPLY_A);
    assert!(split_pins(&open).is_empty(), "nothing is at the second place");
    draw(open.page(), &[(SUPPLY_B, (50_800, 40_000))]);
    assert!(split_pins(&open).is_empty(), "a wire that leads nowhere");

    let mut joined = amplifiers();
    draw(joined.page(), &[(SUPPLY_A, SUPPLY_B)]);
    assert!(split_pins(&joined).is_empty(), "a wire between them");
}

#[test]
fn t_net_05_wires_that_lead_only_to_pins_of_other_nets_belong_to_the_first_of_these() {
    let mut open = amplifiers();
    label(open.page(), "VEE", SUPPLY_A);
    draw(open.page(), &[(SUPPLY_B, (50_800, 40_000))]);
    assert_eq!(listed(&open), ["V+: U1.8", "VEE: U1.4"]);
    assert_eq!(nets(&open).net(&"VEE".into()).unwrap().wires, [open.circuit.pages[0].wires[0].id]);

    // Both units show both supply pins, and only at the second one they are joined.
    let mut sample = Sample::new();
    add_symbol(&mut sample, "TWO", |symbol| {
        let unit = &mut symbol.units[0];
        (unit.pins[0].number, unit.pins[1].number) = ("8".into(), "4".into());
        symbol.units.push(symbol.units[0].clone());
    });
    let mut sample = sample.with("TWO", &["U1"]);
    let template = component(&mut sample, "U1").units[0];
    let place = |unit, x| UnitPlace { unit, at: point((x, 50_800)), ..template };
    component(&mut sample, "U1").units = vec![place(1, 25_400), place(2, 50_800)];
    label(sample.page(), "VCC", OUT_A);
    label(sample.page(), "VEE", SUPPLY_A);
    draw(sample.page(), &[(OUT_B, SUPPLY_B)]);
    assert_eq!(listed(&sample), ["VCC: U1.8", "VEE: U1.4"]);
    assert_eq!(split_pins(&sample), ["U1.8: VCC and VEE on page 1 at (50800, 54610)"]);
    assert_eq!(nets(&sample).net(&"VEE".into()).unwrap().wires, [sample.circuit.pages[0].wires[0].id]);
}

#[test]
fn t_net_05_the_same_number_twice_in_one_unit_is_one_pin() {
    let mut sample = Sample::new().with("R", &["R1"]);
    add_symbol(&mut sample, "TWICE", |symbol| symbol.units[0].pins[1].number = "1".into());
    let mut sample = sample.with("TWICE", &["U1"]);
    let below = end_of(&sample, "U1", "1");
    label(sample.page(), "GND", (below.0, below.1 + 7_620));
    label(sample.page(), "VEE", below);
    assert_eq!(listed(&sample), ["GND: U1.1", "VEE:"]);
    assert_eq!(split_pins(&sample), [format!("U1.1: GND and VEE on page 1 at {below:?}")]);
}

#[test]
fn t_net_05_wires_that_are_no_net_of_their_own_use_up_no_name() {
    let mut sample = Sample::new().with("R", &["R1", "R2"]);
    add_symbol(&mut sample, "FOUR", |symbol| {
        let pins = &mut symbol.units[0].pins;
        let drawn = pins[0].clone();
        pins.extend([5_080, 10_160].map(|x| Pin { at: point((x, 0)), ..drawn.clone() }));
        pins.iter_mut().for_each(|pin| (pin.number, pin.name) = ("1".into(), "GND".into()));
    });
    let mut sample = sample.with("FOUR", &["U1"]);
    let [below, above, beside, far] = [(76_200, 97_790), (76_200, 105_410), (81_280, 101_600), (86_360, 101_600)];
    draw(sample.page(), &[(below, R1_1), (above, beside), (far, (50_800, 105_410))]);
    assert_eq!(listed(&sample), ["Net-(U1-GND): U1.1 R1.1", "Net-(U1-GND)_1: R2.1"]);
}

/// The hidden pin is on the net of its name, although its unit is on no page.
#[test]
fn t_net_05_a_unit_without_a_place_is_noted_where_the_other_one_stands() {
    let mut sample = Sample::new();
    add_symbol(&mut sample, "GATE", |symbol| {
        let mut second = symbol.units[0].clone();
        let pin = &mut second.pins[0];
        (pin.name, pin.kind, pin.hidden) = ("VCC".into(), PinKind::PowerInput, true);
        symbol.units.push(second);
    });
    let mut sample = sample.with("GATE", &["U1"]);
    let end = end_of(&sample, "U1", "1");
    label(sample.page(), "+5V", end);
    assert_eq!(listed(&sample), ["+5V: U1.1", "VCC:"]);
    assert_eq!(split_pins(&sample), [format!("U1.1: +5V and VCC on page 1 at {end:?}")]);
}

#[test]
fn t_net_05_hidden_supply_pins_are_on_the_net_of_their_name() {
    let mut sample = Sample::new().with("R", &["R1"]);
    add_symbol(&mut sample, "LOGIC", |symbol| {
        for (pin, name) in symbol.units[0].pins.iter_mut().zip(["+3V3", "GND"]) {
            (pin.name, pin.kind, pin.hidden) = (name.into(), PinKind::PowerInput, true);
        }
    });
    let mut sample = sample.with("LOGIC", &["U1", "U2"]).connect("GND", &[("R1", "2")]);
    assert_eq!(listed(&sample), ["+3V3: U1.1 U2.1", "GND: R1.2 U1.2 U2.2"]);

    let end = end_of(&sample, "U1", "1");
    draw(sample.page(), &[(end, R1_1)]);
    label(sample.page(), "+5V", R1_1);
    let netlist = nets(&sample);
    assert_eq!(lines(&sample, &netlist), ["+3V3: R1.1 U1.1 U2.1", "GND: R1.2 U1.2 U2.2"]);
    assert_eq!(netlist.meetings[0].names, ["+3V3".into(), "+5V".into()]);

    for (what, change) in [
        ("shown", (|pin| pin.hidden = false) as fn(&mut Pin)),
        ("passive", |pin| pin.kind = PinKind::Passive),
        ("without a name", |pin| pin.name.clear()),
    ] {
        let mut sample = Sample::new();
        add_symbol(&mut sample, "ONE", |symbol| {
            let pin = &mut symbol.units[0].pins[0];
            (pin.name, pin.kind, pin.hidden) = ("VCC".into(), PinKind::PowerInput, true);
            change(pin);
        });
        assert!(listed(&sample.with("ONE", &["U1"])).is_empty(), "{what}");
    }
}

#[test]
fn t_net_05_a_unit_without_a_place_keeps_the_names_at_its_pins() {
    let mut sample = amplifiers().connect("OUT", &[("U1", "7"), ("R1", "1")]).connect("VDD", &[("U1", "8")]);
    component(&mut sample, "U1").units.truncate(1);
    assert_eq!(listed(&sample), ["OUT: R1.1 U1.7", "VDD: U1.8"]);
    assert!(nets(&sample).meetings.is_empty());

    component(&mut sample, "U1").units[0].page = PageId::new();
    assert_eq!(listed(&sample), ["OUT: R1.1 U1.7", "VDD: U1.8"], "a page that does not exist");
}

#[test]
fn a_component_without_its_symbol_has_the_pins_that_it_names() {
    let mut sample = Sample::new().with("R", &["R1", "R2"]).connect("SDA", &[("R1", "1"), ("R2", "1"), ("R2", "77")]);
    component(&mut sample, "R1").symbol = SymbolId::new();
    component(&mut sample, "R1").pins.insert("2".into(), PinUse::Unused);
    draw(sample.page(), &[(R1_1, R1_2)]);
    assert_eq!(listed(&sample), ["SDA: R1.1 R2.1 R2.77"]);

    let mut sample = Sample::new().with("R", &["R1"]);
    supply(sample.page(), SymbolId::new(), "GND", R1_1);
    assert!(listed(&sample).is_empty(), "nobody knows where the pin of the supply symbol is");
}

#[test]
fn turned_and_mirrored_units_connect_where_their_pins_are() {
    let cases = [
        (Turn::None, false, (-7_620, 2_540), (-2_540, 0)),
        (Turn::Quarter, false, (-2_540, -7_620), (0, -2_540)),
        (Turn::Half, false, (7_620, -2_540), (2_540, 0)),
        (Turn::ThreeQuarters, false, (2_540, 7_620), (0, 2_540)),
        (Turn::None, true, (7_620, 2_540), (2_540, 0)),
        (Turn::Quarter, true, (2_540, -7_620), (0, -2_540)),
    ];
    for (turn, mirrored, pin, wire) in cases {
        let mut sample = Sample::new().with("R", &["R1"]).with("MCU", &["U1"]).connect("SDA", &[("U1", "3")]);
        let at = sample.circuit.by_reference("U1").unwrap().units[0].at;
        let place = &mut component(&mut sample, "U1").units[0];
        (place.turn, place.mirrored) = (turn, mirrored);
        let end = (at.x / 1000 + pin.0 + wire.0, at.y / 1000 + pin.1 + wire.1);
        draw(sample.page(), &[(R1_1, end)]);
        assert_eq!(listed(&sample), ["SDA: R1.1 U1.3"], "{turn:?} {mirrored}");
    }
}
