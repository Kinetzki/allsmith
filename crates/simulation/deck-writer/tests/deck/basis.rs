use std::sync::Arc;

use allsmith_deck_writer::{DeckError, write};
use allsmith_electronics_model::NetName;
use allsmith_simulation_state::{Basis, LeftOut, PartInBasis, WhyLeftOut};

use crate::{at_rest, parts, rc, state, with_values};

fn nets(names: &[&str]) -> Vec<NetName> {
    names.iter().map(|name| NetName::new(name)).collect()
}

#[test]
fn t_deck_04_components_without_model_or_value_are_named_with_their_nets() {
    let sample = rc().with("MCU", &["U1"]).with("R", &["R2", "R3"]);
    let sample = sample.connect("OUT", &[("U1", "3"), ("R2", "1")]).connect("GND", &[("U1", "2"), ("R2", "2")]);
    let sample = with_values(sample, &[("R2", "DNP")]);
    let deck = write(&state(&sample), &at_rest()).unwrap();
    let left_out = |reference: &str, reason, touched: &[&str]| LeftOut {
        part: PartInBasis { component: sample.id_of(reference), reference: reference.into() },
        reason,
        nets: nets(touched),
    };
    let expected = [
        left_out("U1", WhyLeftOut::NoModel, &["GND", "OUT"]),
        left_out("R2", WhyLeftOut::ValueUnreadable, &["GND", "OUT"]),
        left_out("R3", WhyLeftOut::ValueUnreadable, &[]),
    ];
    assert_eq!(deck.basis.left_out, expected);
    assert_eq!(deck.names.components, ["R1", "C1"]);
}

#[test]
fn t_deck_05_parts_with_nothing_to_simulate_are_only_counted() {
    let mut sample = with_values(rc().with("Conn", &["J1"]).with("R", &["R2"]), &[("R2", "1k")]);
    Arc::make_mut(&mut sample.circuit.components[3]).fitted = false;
    let deck = write(&state(&sample), &at_rest()).unwrap();
    let (left_out, models, held, old_models) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let expected = Basis { zero: "GND".into(), left_out, models, held, nothing_to_simulate: 2, old_models };
    assert_eq!(deck.basis, expected);

    let connector = parts().with("Conn", &["J1"]).connect("GND", &[("J1", "1")]).connect("VIN", &[("J1", "2")]);
    assert_eq!(write(&state(&connector), &at_rest()), Err(DeckError::NothingToSimulate));
}

#[test]
fn t_deck_06_nets_without_a_way_to_0_volts_are_held_and_named() {
    // Between two capacitors, two nets with a resistor between them, and a net where nothing is simulated.
    let sample = rc().with("C", &["C2", "C3"]).with("R", &["R2"]).with("L", &["L1"]).with("Conn", &["J1"]);
    let sample = sample.connect("OUT", &[("C2", "1"), ("L1", "1")]).connect("COIL", &[("L1", "2")]);
    let sample = sample.connect("MIDDLE", &[("C2", "2"), ("C3", "1"), ("R2", "1")]);
    let sample = sample.connect("BEYOND", &[("R2", "2")]).connect("GND", &[("C3", "2")]);
    let sample = sample.connect("PLUG", &[("J1", "1")]);
    let sample = with_values(sample, &[("C2", "1u"), ("C3", "1u"), ("R2", "1k"), ("L1", "1m")]);
    let deck = write(&state(&sample), &at_rest()).unwrap();
    assert_eq!(deck.basis.held, nets(&["BEYOND", "MIDDLE", "PLUG"]));
    let holding: Vec<&str> = deck.text.lines().filter(|line| line.starts_with("rheld")).collect();
    assert_eq!(holding, ["rheld1 n1 0 1e9", "rheld2 n5 0 1e9"]);
}
