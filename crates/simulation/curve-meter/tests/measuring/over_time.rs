use std::f64::consts::{FRAC_1_SQRT_2, TAU};

use allsmith_electronics_model::{Reading, TimeSpan};
use allsmith_simulation_state::{Axis, Curves, Measured, NoValue, Unit, Values};

use crate::{asked, at, close, curves, measured, quantity, rc, value};

/// Its steps are up to four times as long as others.
fn uneven_times(end: f64, steps: u32) -> Vec<f64> {
    let share = |step: u32| f64::from(step) / f64::from(steps);
    (0..=steps).map(|step| end * (share(step) + 0.6 / TAU * (share(step) * TAU).sin())).collect()
}

fn over_time(times: &[f64], volts: impl Fn(f64) -> f64) -> Curves {
    let values = times.iter().map(|time| volts(*time)).collect();
    curves(Axis::Time(times.to_vec()), [("OUT", Values::Real(values))])
}

/// 1 V and 1 kHz.
fn sine() -> Curves {
    over_time(&uneven_times(5e-3, 5000), |time| (TAU * 1000.0 * time).sin())
}

fn during(curves: &Curves, reading: Reading, part: Option<(f64, Option<f64>)>) -> Measured {
    let mut asked = asked(at("OUT"), reading);
    asked.measurement.during = part.map(|(from, to)| TimeSpan { from: quantity(from), to: to.map(quantity) });
    measured(curves, asked)
}

#[test]
fn t_meter_02_values_of_a_sine_over_time() {
    for (reading, unit, expected, tolerance) in [
        (Reading::Lowest, Unit::Volts, -1.0, 1e-4),
        (Reading::Highest, Unit::Volts, 1.0, 1e-4),
        (Reading::Average, Unit::Volts, 0.0, 1e-5),
        (Reading::Effective, Unit::Volts, FRAC_1_SQRT_2, 1e-4),
        (Reading::Ripple, Unit::Volts, 2.0, 1e-4),
        (Reading::Frequency, Unit::Hertz, 1000.0, 0.1),
        (Reading::Reached { level: quantity(0.5) }, Unit::Seconds, 1e-3 / 12.0, 1e-8),
        (Reading::Reached { level: quantity(-0.5) }, Unit::Seconds, 7e-3 / 12.0, 1e-8),
    ] {
        close(value(&during(&sine(), reading, None), unit), expected, tolerance);
    }
}

#[test]
fn t_meter_02_only_a_part_of_the_time_counts() {
    let half = Some((0.0, Some(0.5e-3)));
    close(value(&during(&sine(), Reading::Lowest, half), Unit::Volts), 0.0, 1e-8);
    // Of a half wave: 2/π.
    close(value(&during(&sine(), Reading::Average, half), Unit::Volts), 2.0 / std::f64::consts::PI, 1e-5);
    let end = Some((4.25e-3, None));
    close(value(&during(&sine(), Reading::Highest, end), Unit::Volts), 1.0, 1e-4);
    close(value(&during(&sine(), Reading::Reached { level: quantity(0.0) }, end), Unit::Seconds), 4.5e-3, 1e-8);
    // The first and last point of the part lie between two of the curve.
    let short = Some((0.1234e-3, Some(0.1235e-3)));
    close(value(&during(&sine(), Reading::Highest, short), Unit::Volts), (TAU * 0.1235).sin(), 1e-4);
    // What was switched on at 0 begins with the first point behind it.
    close(value(&during(&rc(), Reading::Lowest, Some((0.0, Some(1e-3)))), Unit::Volts), 0.0, 1e-2);
}

#[test]
fn t_meter_02_a_part_until_the_first_point_has_the_value_of_that_point() {
    let few = over_time(&[1.0, 2.0, 4.0], |time| -3.0 * time);
    for end in [0.5, 1.0] {
        let measured = |reading| during(&few, reading, Some((0.0, Some(end))));
        for (reading, expected) in [
            (Reading::Lowest, -3.0),
            (Reading::Highest, -3.0),
            (Reading::Average, -3.0),
            (Reading::Effective, 3.0),
            (Reading::Ripple, 0.0),
        ] {
            assert_eq!(value(&measured(reading.clone()), Unit::Volts), expected, "{reading:?} until {end}");
        }
        assert_eq!(value(&measured(Reading::Reached { level: quantity(-3.0) }), Unit::Seconds), 1.0);
        assert_eq!(measured(Reading::Reached { level: quantity(0.0) }).outcome, NoValue::NeverReached.into());
        assert_eq!(measured(Reading::Frequency).outcome, NoValue::NoPeriod.into());
    }
}

#[test]
fn t_meter_02_what_does_not_repeat_itself_has_no_frequency() {
    let times = uneven_times(5e-3, 1000);
    for curves in [
        over_time(&times, |_| 5.0),
        over_time(&times, |time| 5.0 + 1e-9 * (TAU * 1e4 * time).sin()),
        over_time(&times, |time| 5.0 * (1.0 - (-time / 1e-3).exp())),
        over_time(&times, |time| if (1e-3..2e-3).contains(&time) { 5.0 } else { 0.0 }),
    ] {
        assert_eq!(during(&curves, Reading::Frequency, None).outcome, NoValue::NoPeriod.into());
    }
    let bumps = over_time(&times, |time| (TAU * 1000.0 * time).sin() + 0.05 * (TAU * 37e3 * time).sin());
    close(value(&during(&bumps, Reading::Frequency, None), Unit::Hertz), 1000.0, 20.0);
}

#[test]
fn a_level_that_is_never_reached_has_no_time() {
    let level = |volts: f64| Reading::Reached { level: quantity(volts) };
    assert_eq!(during(&rc(), level(5.0), None).outcome, NoValue::NeverReached.into());
    close(value(&during(&rc(), level(5.0 * (1.0 - (-2.0f64).exp())), None), Unit::Seconds), 2e-3, 1e-8);
    assert_eq!(during(&sine(), level(0.0), Some((0.6e-3, Some(0.9e-3)))).outcome, NoValue::NeverReached.into());
}
