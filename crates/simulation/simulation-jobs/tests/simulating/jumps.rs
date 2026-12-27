//! What the real simulator makes of a voltage right behind a jump (F60).

use std::sync::Arc;

use allsmith_electronics_model::{
    Calculation, Measurand, Measurement, Place, Reading, Signal, Source, Start, Supplied, TestSetup, TimeSpan,
    testing::{Sample, two_pins},
};
use allsmith_simulation_jobs::JobState;
use allsmith_simulation_state::Outcome;
use allsmith_simulator_client::SimulatorProgram;

use crate::bench::{Bench, at_rest, quantity};

/// Parts side by side from `OUT` to `GND`.
fn beside(parts: [(&str, &str, &str); 2]) -> Sample {
    let mut sample = Sample::new();
    sample.symbols.push(Arc::new(two_pins("L", "L")));
    for (symbol, reference, value) in parts {
        sample = sample.with(symbol, &[reference]);
        Arc::make_mut(sample.circuit.components.last_mut().unwrap()).value = value.into();
    }
    let ends = |pin| parts.map(|(_, reference, _)| (reference, pin));
    sample.connect("OUT", &ends("1")).connect("GND", &ends("2"))
}

/// Of a current that jumps from 0 to 10 mA after 5 ms, within 20 ms.
fn measured(sample: Sample, value: Reading, during: Option<TimeSpan>) -> f64 {
    let pulse = Signal::Pulses {
        low: quantity(0.0),
        high: quantity(0.01),
        delay: quantity(5e-3),
        rise: Some(quantity(1e-6)),
        fall: None,
        width: None,
        period: None,
    };
    let source =
        Source { gives: Supplied::Current(pulse), plus: Place::Net("OUT".into()), ..at_rest().sources.remove(0) };
    let voltage = Measurand::Voltage { plus: Place::Net("OUT".into()), minus: None };
    let setup = TestSetup {
        sources: vec![source],
        calculation: Calculation::OverTime { duration: quantity(0.02), start: Start::AtRest, largest_step: None },
        measurements: vec![Measurement { of: voltage, value, during, ..at_rest().measurements.remove(0) }],
        ..at_rest()
    };
    let simulator = Arc::new(SimulatorProgram::beside_current_exe().unwrap());
    let end = Bench::with(sample, simulator).simulate(setup);
    let JobState::Done { measurements, .. } = &end.state else { panic!("{:?}", end.state) };
    let Outcome::Value(volts) = measurements[0].outcome else { panic!("{measurements:?}") };
    volts
}

#[test]
fn t_deck_19_a_coil_is_quiet_soon_after_its_current_has_jumped() {
    let coil = || beside([("L", "L1", "10u"), ("R", "R1", "1k")]);
    let highest = measured(coil(), Reading::Highest, None);
    assert!((highest - 0.1).abs() < 0.01, "10 µH and 10 mA within 1 µs: {highest} V");
    let later = TimeSpan { from: quantity(0.01), to: Some(quantity(0.02)) };
    let ripple = measured(coil(), Reading::Ripple, Some(later));
    assert!(ripple < 1e-6, "{ripple} V go up and down without end");
}

#[test]
fn t_deck_19_a_voltage_does_not_shoot_over_its_end() {
    let highest = measured(beside([("C", "C1", "1n"), ("R", "R1", "1k")]), Reading::Highest, None);
    assert!((10.0..10.02).contains(&highest), "{highest} V instead of 10 V");
}
