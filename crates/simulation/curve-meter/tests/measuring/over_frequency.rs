use std::f64::consts::TAU;

use allsmith_electronics_model::{Reading, Towards};
use allsmith_simulation_state::{Axis, Curves, NoValue, Outcome, Unit, Values};

use crate::{at, between, close, curves, outcome, quantity, value};

/// 1 / (2π · 1 kΩ · 1 µF).
const CORNER: f64 = 159.155;

/// The RC circuit from 1 Hz to 100 kHz with 20 points per decade, at the capacitor and at the resistor.
fn filters() -> Curves {
    let frequencies: Vec<f64> = (0..=100).map(|step| 10f64.powf(f64::from(step) / 20.0)).collect();
    let low = |frequency: &f64| {
        let size = TAU * frequency * 1e-3;
        [1.0 / (1.0 + size * size), -size / (1.0 + size * size)]
    };
    let values = |of: &dyn Fn(&f64) -> [f64; 2]| Values::Complex(frequencies.iter().map(of).collect());
    let nets = [("OUT", values(&low)), ("VIN", values(&|_| [1.0, 0.0])), ("SHORT", values(&|_| [0.0, 0.0]))];
    curves(Axis::Frequency(frequencies.clone()), nets)
}

fn towards(towards: Towards) -> Reading {
    Reading::Cutoff { towards }
}

#[test]
fn t_meter_03_values_of_the_rc_circuit_over_frequency() {
    let of = |reading| outcome(&filters(), at("OUT"), reading);
    close(value(&of(towards(Towards::HigherFrequencies)), Unit::Hertz), CORNER, CORNER * 0.003);
    close(value(&of(Reading::Gain { frequency: quantity(CORNER) }), Unit::Decibels), -3.0103, 0.01);
    close(value(&of(Reading::Angle { frequency: quantity(CORNER) }), Unit::Degrees), -45.0, 0.05);
    close(value(&of(Reading::HighestGain), Unit::Decibels), 0.0, 1e-3);
    close(value(&of(Reading::Gain { frequency: quantity(1e4) }), Unit::Decibels), -35.96, 0.01);
}

#[test]
fn t_meter_03_the_other_side_of_a_filter() {
    let high = || between("VIN", "OUT");
    let found = outcome(&filters(), high(), towards(Towards::LowerFrequencies));
    close(value(&found, Unit::Hertz), CORNER, CORNER * 0.003);
    let angle = outcome(&filters(), high(), Reading::Angle { frequency: quantity(CORNER) });
    close(value(&angle, Unit::Degrees), 45.0, 0.05);
}

#[test]
fn t_meter_03_a_gain_that_never_drops_has_no_cutoff() {
    for (subject, side) in [
        (at("VIN"), Towards::HigherFrequencies),
        (at("SHORT"), Towards::HigherFrequencies),
        (at("OUT"), Towards::LowerFrequencies),
    ] {
        assert_eq!(outcome(&filters(), subject, towards(side)), NoValue::NeverReached.into());
    }
    let silent = outcome(&filters(), at("SHORT"), Reading::HighestGain);
    assert_eq!(silent, Outcome::Value { value: -400.0, unit: Unit::Decibels });
}

#[test]
fn an_angle_can_go_past_half_a_turn() {
    let at_angle = |degrees: f64| [degrees.to_radians().cos(), degrees.to_radians().sin()];
    let values = Values::Complex(vec![at_angle(-170.0), at_angle(170.0)]);
    let curves = curves(Axis::Frequency(vec![1.0, 100.0]), [("OUT", values)]);
    let angle = outcome(&curves, at("OUT"), Reading::Angle { frequency: quantity(10f64.powf(0.5)) });
    close(value(&angle, Unit::Degrees), -175.0, 1e-3);
}
