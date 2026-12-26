//! Measures curves, and makes them small enough to be shown.

mod over_frequency;
mod over_time;
mod spot;
mod thinned;

use std::borrow::Cow;

use allsmith_electronics_model::{Measurement, NetName, Quantity, Reading};
use allsmith_simulation_state::{Asked, Axis, Basis, Curves, Measured, NoValue, Outcome, PinAt, Subject, Unit, Values};

pub use over_frequency::{angles, gains};
pub use thinned::thin;

/// What each measurement of the test setup finds in the curves, in their order.
pub fn measure(curves: &Curves, basis: &Basis, asked: &[Asked]) -> Vec<Measured> {
    let measured = |asked: &Asked| {
        let Asked { measurement, subject } = asked;
        let found = value(curves, basis, asked).map(shown);
        Measured {
            name: measurement.name.clone(),
            passed: judged(measurement, found.ok()),
            outcome: found.map_or_else(Outcome::from, |value| Outcome::Value { value, unit: unit(asked) }),
            without: left_out_at(subject, basis),
        }
    };
    asked.iter().map(measured).collect()
}

fn value(curves: &Curves, basis: &Basis, asked: &Asked) -> Result<f64, NoValue> {
    let Measurement { value: reading, during, .. } = &asked.measurement;
    let values = values(curves, basis, &asked.subject)?;
    match (&curves.axis, &*values) {
        (Axis::AtRest, Values::Real(values)) if *reading == Reading::AtRest => Ok(values[0]),
        (Axis::Time(times), Values::Real(values)) => over_time::value(times, values, reading, during.as_ref()),
        (Axis::Frequency(frequencies), Values::Complex(values)) => over_frequency::value(frequencies, values, reading),
        _ => Err(NoValue::NotRecorded),
    }
}

/// With as many digits as the simulator is sure of. It is judged like this, too, so nobody sees a value at a limit that
/// has not passed (A314).
fn shown(value: f64) -> f64 {
    format!("{value:.5e}").parse().expect("it was written as a number")
}

fn judged(measurement: &Measurement, value: Option<f64>) -> Option<bool> {
    let Measurement { at_least, at_most, .. } = measurement;
    if at_least.is_none() && at_most.is_none() {
        return None;
    }
    let is_within = |value: f64| {
        at_least.is_none_or(|least| value >= least.get()) && at_most.is_none_or(|most: Quantity| value <= most.get())
    };
    Some(value.is_some_and(is_within))
}

fn unit(asked: &Asked) -> Unit {
    match asked.measurement.value {
        Reading::Frequency | Reading::Cutoff { .. } => Unit::Hertz,
        Reading::Reached { .. } => Unit::Seconds,
        Reading::Gain { .. } | Reading::HighestGain => Unit::Decibels,
        Reading::Angle { .. } => Unit::Degrees,
        Reading::AtRest
        | Reading::AtTime { .. }
        | Reading::Lowest
        | Reading::Highest
        | Reading::Average
        | Reading::Effective
        | Reading::Ripple => match asked.subject {
            Subject::Voltage { .. } => Unit::Volts,
            Subject::Current(_) => Unit::Amperes,
            Subject::Power(_) | Subject::NotSimulated => Unit::Watts,
        },
    }
}

/// Nearly every component touches the 0 V net, but none of them changes its voltage.
fn left_out_at(subject: &Subject, basis: &Basis) -> Vec<String> {
    let nets: Vec<&NetName> = match subject {
        Subject::Voltage { plus, minus } => vec![plus, minus],
        Subject::Current(pin) => pin.net.iter().collect(),
        Subject::Power(pins) => pins.iter().filter_map(|pin| pin.net.as_ref()).collect(),
        Subject::NotSimulated => Vec::new(),
    };
    let touches = |net: &NetName| *net != basis.zero && nets.contains(&net);
    let left_out = basis.left_out.iter().filter(|left_out| left_out.nets.iter().any(touches));
    left_out.map(|left_out| left_out.reference.clone()).collect()
}

fn values<'a>(curves: &'a Curves, basis: &Basis, subject: &Subject) -> Result<Cow<'a, Values>, NoValue> {
    match subject {
        Subject::Voltage { plus, minus } => {
            difference(voltage(curves, basis, plus)?, voltage(curves, basis, minus)?).ok_or(NoValue::NotRecorded)
        }
        Subject::Current(pin) => current(curves, pin).map(Cow::Borrowed),
        Subject::Power(pins) => power(curves, basis, pins).map(|power| Cow::Owned(Values::Real(power))),
        Subject::NotSimulated => Err(NoValue::NotSimulated),
    }
}

/// None for the net at 0 V.
fn voltage<'a>(curves: &'a Curves, basis: &Basis, net: &NetName) -> Result<Option<&'a Values>, NoValue> {
    if *net == basis.zero {
        return Ok(None);
    }
    if basis.held.contains(net) {
        return Err(NoValue::NetIsHeld);
    }
    curves.nets.get(net).map(Some).ok_or(NoValue::NotRecorded)
}

fn current<'a>(curves: &'a Curves, pin: &PinAt) -> Result<&'a Values, NoValue> {
    curves.currents.get(&pin.pin).ok_or(NoValue::NotRecorded)
}

fn difference<'a>(plus: Option<&'a Values>, minus: Option<&'a Values>) -> Option<Cow<'a, Values>> {
    let negative = |[real, imaginary]: &[f64; 2]| [-real, -imaginary];
    let values = match (plus, minus) {
        (Some(plus), None) => return Some(Cow::Borrowed(plus)),
        (None, Some(Values::Real(minus))) => Values::Real(minus.iter().map(|minus| -minus).collect()),
        (None, Some(Values::Complex(minus))) => Values::Complex(minus.iter().map(negative).collect()),
        (Some(Values::Real(plus)), Some(Values::Real(minus))) => {
            Values::Real(plus.iter().zip(minus).map(|(plus, minus)| plus - minus).collect())
        }
        (Some(Values::Complex(plus)), Some(Values::Complex(minus))) => {
            Values::Complex(plus.iter().zip(minus).map(|(a, b)| [a[0] - b[0], a[1] - b[1]]).collect())
        }
        _ => return None,
    };
    Some(Cow::Owned(values))
}

fn power(curves: &Curves, basis: &Basis, pins: &[PinAt]) -> Result<Vec<f64>, NoValue> {
    let mut power = vec![0.0; curves.axis.points()];
    for pin in pins {
        let Some(net) = &pin.net else { continue };
        let voltage = match voltage(curves, basis, net)? {
            None => continue,
            Some(Values::Real(voltage)) => voltage,
            Some(Values::Complex(_)) => return Err(NoValue::NotRecorded),
        };
        let Values::Real(current) = current(curves, pin)? else { return Err(NoValue::NotRecorded) };
        for ((power, voltage), current) in power.iter_mut().zip(voltage).zip(current) {
            *power += voltage * current;
        }
    }
    Ok(power)
}
