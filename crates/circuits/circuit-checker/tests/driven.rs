//! T-ERC-03: inputs and supply pins that nothing feeds.

mod common;

use allsmith_electronics_model::{PinKind::*, testing::Sample, *};
use allsmith_electronics_state::CircuitRule;

use common::*;

const NOT_DRIVEN: &[CircuitRule] = &[CircuitRule::PinNotDriven, CircuitRule::PowerPinNotDriven];

/// A pin of this kind and one of the other kind on the net X.
fn joined(kind: PinKind, other: PinKind) -> Sample {
    parts(&[("U1", &[("1", "", other)]), ("U2", &[("4", "IN", kind)])]).connect("X", &[("U1", "1"), ("U2", "4")])
}

#[test]
fn t_erc_03_an_input_needs_something_that_drives_it() {
    let expected = ["error: nothing drives pin 4 of U2 (IN, input), because the net X has no output"];
    for other in [Free, Unspecified, OpenCollector, OpenEmitter] {
        assert_eq!(texts(&joined(Input, other), NOT_DRIVEN), expected, "{other:?}");
    }
    for other in [Output, Bidirectional, TriState, Passive, PowerOutput] {
        assert_eq!(texts(&joined(Input, other), NOT_DRIVEN), [""; 0], "{other:?}");
    }
    let sample = joined(Input, Input);
    let expected = ["error: nothing drives pin 1 of U1 (input), because the net X has no output"];
    assert_eq!(texts(&sample, NOT_DRIVEN), expected, "one for the whole net");
    assert_eq!(places(&sample, NOT_DRIVEN), [(vec!["U1.1".to_owned()], end_of(&sample, "U1", "1"))]);
}

#[test]
fn t_erc_03_a_supply_pin_needs_a_power_output() {
    let expected =
        ["error: nothing feeds pin 4 of U2 (IN, power input), because the net X has no power output and no PWR_FLAG"];
    for other in [Input, Output, Bidirectional, TriState, Passive, Free, Unspecified, OpenCollector, OpenEmitter] {
        assert_eq!(texts(&joined(PowerInput, other), NOT_DRIVEN), expected, "{other:?}");
    }
    assert_eq!(texts(&joined(PowerInput, PowerOutput), NOT_DRIVEN), [""; 0]);
}

#[test]
fn t_erc_03_the_mark_pwr_flag_feeds_a_net() {
    let mut sample = joined(PowerInput, Passive);
    add_flag(&mut sample);
    let end = end_of(&sample, "U1", "1");
    let above = (end.0, end.1 + 10_160);
    supply(&mut sample, "PWR_FLAG", above);
    assert_eq!(texts(&sample, NOT_DRIVEN).len(), 1, "it stands elsewhere");
    draw(&mut sample, &[(end, above)]);
    assert_eq!(texts(&sample, NOT_DRIVEN), [""; 0], "at the end of a wire");

    let (left, right) = (end.0 - 10_160, end.0 + 10_160);
    let passing = [
        ("upright", vec![(end, (end.0, end.1 + 20_320))]),
        ("level", vec![(end, (left, end.1)), ((left, end.1), (left, above.1)), ((left, above.1), (right, above.1))]),
        ("slanted", vec![(end, (left, end.1)), ((left, end.1), (right, end.1 + 20_320))]),
    ];
    for (case, wires) in passing {
        sample.page().wires.clear();
        draw(&mut sample, &wires);
        assert_eq!(texts(&sample, NOT_DRIVEN), [""; 0], "on the middle of a wire: {case}");
    }
}

#[test]
fn t_erc_03_a_mark_belongs_to_the_net_of_whatever_it_stands_at() {
    let at = (50_800, 25_400);
    let fed = |stand: &dyn Fn(&mut Sample)| {
        let mut sample = Sample::new().with("R", &["R1"]).connect("GND", &[("R1", "1"), ("R1", "2")]);
        add_flag(&mut sample);
        supply(&mut sample, "PWR_FLAG", at);
        supply(&mut sample, "GND", (76_200, 25_400));
        stand(&mut sample);
        texts(&sample, NOT_DRIVEN).is_empty()
    };
    assert!(!fed(&|_| ()));
    assert!(fed(&|sample| label(sample, "GND", at)));
    assert!(fed(&|sample| supply(sample, "GND", at)));
    assert!(!fed(&|sample| label(sample, "AGND", at)));
    let short_wire = |sample: &mut Sample| {
        // The name of R2 stands at the end of a wire of 2.54 mm above its first pin.
        let mut other = sample.component("R", "R2");
        other.units[0].at = Point::um(at.0, at.1 - 3_810 - 2_540);
        sample.circuit.components.push(other.into());
        *sample = sample.clone().connect("GND", &[("R2", "1")]);
    };
    assert!(fed(&short_wire));
}

#[test]
fn t_erc_03_supply_symbols_need_feeding_as_well() {
    let mut sample = Sample::new().with("R", &["R1"]);
    let end = end_of(&sample, "R1", "2");
    supply(&mut sample, "GND", end);
    let expected =
        ["error: nothing feeds the supply symbol GND, because the net GND has no power output and no PWR_FLAG"];
    assert_eq!(texts(&sample, NOT_DRIVEN), expected);
    assert_eq!(places(&sample, NOT_DRIVEN), [(vec!["the symbol GND".to_owned()], end)]);

    let sample = sample.with("MCU", &["U1"]).connect("GND", &[("U1", "5"), ("U1", "2")]);
    let expected = [
        "error: nothing feeds pin 2 of U1 (GND, power input), because the net GND has no power output and no PWR_FLAG",
    ];
    assert_eq!(texts(&sample, NOT_DRIVEN), expected, "a pin of a component is named before a supply symbol");
}

/// The mark says that somebody has thought about this net, and nobody knows what a component without a symbol does.
#[test]
fn t_erc_03_nets_that_are_open_on_purpose_or_partly_unknown_are_left_out() {
    let mut sample = joined(Input, Input);
    sample.symbols.retain(|symbol| symbol.name != "U1");
    assert_eq!(texts(&sample, NOT_DRIVEN), [""; 0]);

    let mut sample = joined(Input, Input);
    component(&mut sample, "U1").pins.insert("1".into(), PinUse::Unused);
    let end = end_of(&sample, "U1", "1");
    label(&mut sample, "X", end);
    assert_eq!(texts(&sample, NOT_DRIVEN), [""; 0]);
}
