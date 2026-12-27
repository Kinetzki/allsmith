//! T-SEAM-69: where circuits come to rest that can hold more than one state, that are slow, or that never rest. With
//! the real simulator.

use std::sync::Arc;

use allsmith_electronics_model::{
    Behavior, ComponentSimulation, DataSheet, SimulationModel, matching_pins,
    testing::{
        Sample,
        simulating::{double_op_amp, models_from_values, mosfet, transistor},
    },
};
use allsmith_session::ErrorCode;
use allsmith_simulation_jobs::JobState;
use allsmith_simulation_state::{AtRest, Outcome};
use allsmith_simulator_client::SimulatorProgram;

use crate::bench::{Bench, at_rest};

fn model(kind: &str) -> SimulationModel {
    let mut model = models_from_values().into_iter().find(|model| model.name == kind).unwrap();
    // Without one, nothing slows it down.
    if let Behavior::DataSheet(DataSheet::Mosfet { input_capacitance, gate_drain_charge, drain_voltage, .. }) =
        &mut model.behavior
    {
        (*input_capacitance, *gate_drain_charge, *drain_voltage) = (None, None, None);
    }
    model
}

/// Each part with its value or the kind of its model, and the nets at its pins from 1 on. 5 V are at `VIN`.
fn circuit(parts: &[(&str, &str, &[&str])]) -> Sample {
    let mut sample = Sample::new();
    sample.symbols.extend([transistor(), mosfet(), double_op_amp()].map(Arc::new));
    for (reference, value, nets) in parts {
        let symbol = match *value {
            "bipolar transistor" => "BC847",
            "mosfet" => "Q_NMOS",
            "op amp" => "LM358",
            _ => &reference[..1],
        };
        sample = sample.with(symbol, &[reference]);
        for (index, net) in nets.iter().enumerate().filter(|(_, net)| !net.is_empty()) {
            sample = sample.connect(net, &[(reference, &(index + 1).to_string())]);
        }
        let known = sample.simulation_models.iter().find(|known| known.name == *value);
        let model = known.cloned().or_else(|| (symbol != &reference[..1]).then(|| Arc::new(model(value))));
        let component = sample.circuit.components.last_mut().unwrap();
        let Some(model) = model else {
            Arc::make_mut(component).value = (*value).into();
            continue;
        };
        let symbol = sample.symbols.iter().find(|symbol| symbol.id == component.symbol).unwrap();
        let mut copies = matching_pins(&model, symbol).unwrap();
        // The second half of an op-amp is not used.
        copies.truncate(1);
        Arc::make_mut(component).simulation = Some(ComponentSimulation::given(model.id, copies));
        if !sample.simulation_models.iter().any(|known| known.id == model.id) {
            sample.simulation_models.push(model);
        }
    }
    sample
}

/// The voltage at `OUT`, and how the simulator has found it.
fn rests(sample: Sample) -> (f64, Option<AtRest>) {
    let state = simulate(sample);
    let JobState::Done { measurements, at_rest, .. } = &state else { panic!("{state:?}") };
    let Outcome::Value(volts) = measurements[0].outcome else { panic!("{state:?}") };
    (volts, *at_rest)
}

fn simulate(sample: Sample) -> JobState {
    Bench::with(sample, Arc::new(SimulatorProgram::beside_current_exe().unwrap())).simulate(at_rest()).state
}

#[test]
fn t_seam_69_two_equal_halves_do_not_stay_in_the_balance() {
    for kind in ["bipolar transistor", "mosfet"] {
        let (volts, at_rest) = rests(circuit(&[
            ("R1", "1k", &["VIN", "OUT"]),
            ("R2", "1k", &["VIN", "OTHER"]),
            ("R3", "10k", &["OUT", "SECOND"]),
            ("R4", "10k", &["OTHER", "FIRST"]),
            ("Q1", kind, &["FIRST", "OUT", "GND"]),
            ("Q2", kind, &["SECOND", "OTHER", "GND"]),
        ]));
        assert!(volts < 0.2 || volts > 4.5, "{kind}: {volts} V is in between");
        assert_eq!(at_rest, Some(AtRest::SwitchedOnInstead), "{kind}");
    }
}

#[test]
fn t_seam_69_a_threshold_with_two_states_has_the_one_after_switching_on() {
    // 2.5 V are between the two thresholds, and the output begins at 0 V.
    let (volts, at_rest) = rests(circuit(&[
        ("R1", "10k", &["VIN", "HALF"]),
        ("R2", "10k", &["HALF", "GND"]),
        ("R3", "10k", &["VIN", "THRESHOLD"]),
        ("R4", "10k", &["THRESHOLD", "GND"]),
        ("R5", "10k", &["OUT", "THRESHOLD"]),
        ("U1", "op amp", &["OUT", "HALF", "THRESHOLD", "GND", "", "", "", "VIN"]),
    ]));
    assert!(volts < 0.2, "{volts} V");
    assert_eq!(at_rest, Some(AtRest::BothWays));
}

/// A quick pair whose supply is slow.
#[test]
fn t_seam_69_the_balance_is_left_in_a_slow_circuit_too() {
    let (volts, at_rest) = rests(circuit(&[
        ("R5", "100k", &["VIN", "SLOW"]),
        ("C1", "10u", &["SLOW", "GND"]),
        ("U1", "op amp", &["SUPPLY", "SUPPLY", "SLOW", "GND", "", "", "", "VIN"]),
        ("R1", "1k", &["SUPPLY", "OUT"]),
        ("R2", "1k", &["SUPPLY", "OTHER"]),
        ("Q1", "mosfet", &["OTHER", "OUT", "GND"]),
        ("Q2", "mosfet", &["OUT", "OTHER", "GND"]),
    ]));
    // The op-amp gives about 3.5 V.
    assert!(volts < 0.2 || volts > 3.0, "{volts} V is in between");
    assert_eq!(at_rest, Some(AtRest::SwitchedOnInstead));
}

/// The input is at 5 V for a long time, and 10 s are too short to lose half of it.
#[test]
fn t_seam_69_a_large_capacitor_gets_the_time_that_it_needs() {
    let (volts, at_rest) = rests(circuit(&[
        ("C1", "10u", &["VIN", "IN"]),
        ("R1", "1M5", &["IN", "GND"]),
        ("R2", "10k", &["OUT", "GND"]),
        ("U1", "op amp", &["OUT", "OUT", "IN", "GND", "", "", "", "VIN"]),
    ]));
    assert!(volts < 0.2, "{volts} V");
    assert_eq!(at_rest, Some(AtRest::BothWays));
}

#[test]
fn t_seam_69_a_circuit_that_swings_has_no_state_at_rest() {
    let state = simulate(circuit(&[
        ("R1", "100k", &["VIN", "THRESHOLD"]),
        ("R2", "100k", &["THRESHOLD", "GND"]),
        ("R3", "100k", &["OUT", "THRESHOLD"]),
        ("R4", "10k", &["OUT", "TIMING"]),
        ("C1", "10n", &["TIMING", "GND"]),
        ("U1", "op amp", &["OUT", "TIMING", "THRESHOLD", "GND", "", "", "", "VIN"]),
    ]));
    let JobState::Failed { error } = state else { panic!("{state:?}") };
    assert_eq!(error.code, ErrorCode::NoSolution, "{error}");
    assert!(error.message.contains("goes up and down without end"), "{error}");
}

/// There is nothing to compare, so it takes no longer than before.
#[test]
fn t_seam_69_one_transistor_has_only_one_state() {
    let (volts, at_rest) = rests(circuit(&[
        ("R1", "47k", &["VIN", "BASE"]),
        ("R2", "10k", &["BASE", "GND"]),
        ("R3", "4k7", &["VIN", "OUT"]),
        ("R4", "1k", &["EMITTER", "GND"]),
        ("Q1", "bipolar transistor", &["BASE", "OUT", "EMITTER"]),
    ]));
    assert!((3.0..4.9).contains(&volts), "{volts} V");
    assert_eq!(at_rest, None);
}
