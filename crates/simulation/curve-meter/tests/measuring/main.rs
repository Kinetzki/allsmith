//! Measurements in curves that are worked out here.

mod at_rest;
mod judged;
mod over_frequency;
mod over_time;
mod several;
mod thinned;

use std::collections::BTreeMap;

use allsmith_curve_meter::measure;
use allsmith_electronics_model::{Measurement, Quantity, Reading};
use allsmith_simulation_state::{Asked, Axis, Basis, Curves, Measured, NoValue, Outcome, PinAt, Subject, Unit, Values};

/// 5 V are switched on at 1 kΩ and 1 µF. The steps are uneven, as those of the simulator, which does not record the
/// moment of switching on.
fn rc() -> Curves {
    let times: Vec<f64> = (0..=2000).map(|step| 5e-3 * (f64::from(step) / 2000.0).powf(1.2)).skip(1).collect();
    let out = times.iter().map(|time| 5.0 * (1.0 - (-time / 1e-3).exp())).collect();
    let vin = vec![5.0; times.len()];
    let loose = vec![0.0; times.len()];
    curves(Axis::Time(times), [("OUT", Values::Real(out)), ("VIN", Values::Real(vin)), ("LOOSE", Values::Real(loose))])
}

fn curves<const N: usize>(axis: Axis, nets: [(&str, Values); N]) -> Curves {
    let nets = nets.into_iter().map(|(name, values)| (name.into(), values)).collect();
    Curves { axis, nets, currents: BTreeMap::new() }
}

/// 5 V, halved by two resistors of 10 kΩ.
fn divider() -> Curves {
    let volts = [("OUT", 2.5), ("VIN", 5.0)].map(|(name, volts)| (name, Values::Real(vec![volts])));
    let amperes = [("R1.1", 2.5e-4), ("R1.2", -2.5e-4), ("R2.1", 2.5e-4), ("R2.2", -2.5e-4)];
    let currents = amperes.map(|(pin, amperes)| (pin.to_owned(), Values::Real(vec![amperes])));
    Curves { currents: currents.into_iter().collect(), ..curves(Axis::AtRest, volts) }
}

fn basis() -> Basis {
    let (left_out, models, old_models) = (Vec::new(), Vec::new(), Vec::new());
    Basis { zero: "GND".into(), left_out, models, held: vec!["LOOSE".into()], nothing_to_simulate: 0, old_models }
}

fn quantity(value: f64) -> Quantity {
    value.try_into().unwrap()
}

fn between(plus: &str, minus: &str) -> Subject {
    Subject::Voltage { plus: plus.into(), minus: minus.into() }
}

fn at(net: &str) -> Subject {
    between(net, "GND")
}

fn pin(pin: &str, net: Option<&str>) -> PinAt {
    PinAt { pin: pin.into(), net: net.map(Into::into) }
}

fn asked(subject: Subject, value: Reading) -> Asked {
    // The meter only looks at the subject, which stands for this place.
    let of = allsmith_electronics_model::Measurand::Power("unused".into());
    let measurement = Measurement { name: "output".into(), of, value, during: None, at_least: None, at_most: None };
    Asked { measurement, subject }
}

fn measured(curves: &Curves, asked: Asked) -> Measured {
    let [measured] = &measure(curves, &basis(), &[asked])[..] else { panic!("one for each") };
    assert_eq!(measured.name, "output");
    measured.clone()
}

fn find(curves: &Curves, subject: Subject, value: Reading) -> Measured {
    measured(curves, asked(subject, value))
}

/// The value, which has to be in this unit.
fn value(measured: &Measured, expected: Unit) -> f64 {
    match measured.outcome {
        Outcome::Value(value) if measured.unit == expected => value,
        _ => panic!("{measured:?}"),
    }
}

fn close(value: f64, expected: f64, tolerance: f64) {
    assert!((value - expected).abs() <= tolerance, "{value} instead of {expected}");
}

#[test]
fn t_meter_01_the_value_at_a_time() {
    let at_time = |subject, time: f64| find(&rc(), subject, Reading::AtTime { time: quantity(time) });
    let expected = 5.0 * (1.0 - (-1.0f64).exp());
    close(expected, 3.1606, 1e-4);
    close(value(&at_time(at("OUT"), 1e-3), Unit::Volts), expected, 1e-5);
    close(value(&at_time(between("OUT", "VIN"), 1e-3), Unit::Volts), expected - 5.0, 1e-5);
    // The moment of switching on is not recorded, so it has the values of the first point behind it.
    close(value(&at_time(at("OUT"), 0.0), Unit::Volts), 0.0, 1e-2);
    close(value(&at_time(at("VIN"), 0.0), Unit::Volts), 5.0, 1e-9);

    let few = curves(Axis::Time(vec![1.0, 2.0, 4.0]), [("OUT", Values::Real(vec![1.0, 3.0, 2.0]))]);
    let at_time = |time: f64| find(&few, at("OUT"), Reading::AtTime { time: quantity(time) });
    // The last step of the simulator can end a rounding error too early.
    for (time, expected) in
        [(0.0, 1.0), (1.0, 1.0), (1.5, 2.0), (2.0, 3.0), (3.0, 2.5), (4.0, 2.0), (4.000_000_001, 2.0)]
    {
        assert_eq!(value(&at_time(time), Unit::Volts), expected, "{time}");
    }
    assert_eq!(at_time(4.1).outcome, NoValue::OutsideTheSimulation.into());
}

#[test]
fn t_meter_04_voltage_current_and_power_at_rest() {
    let at_rest = |subject, unit| value(&find(&divider(), subject, Reading::AtRest), unit);
    assert_eq!(at_rest(at("OUT"), Unit::Volts), 2.5);
    assert_eq!(at_rest(between("GND", "OUT"), Unit::Volts), -2.5);
    assert_eq!(at_rest(between("VIN", "OUT"), Unit::Volts), 2.5);
    assert_eq!(at_rest(Subject::Current(pin("R1.2", Some("OUT"))), Unit::Amperes), -2.5e-4);
    for pins in [
        vec![pin("R1.1", Some("VIN")), pin("R1.2", Some("OUT"))],
        vec![pin("R2.1", Some("OUT")), pin("R2.2", Some("GND"))],
        vec![pin("R2.1", Some("OUT")), pin("R2.3", None)],
    ] {
        assert_eq!(at_rest(Subject::Power(pins), Unit::Watts), 6.25e-4);
    }
}

#[test]
fn t_meter_04_power_over_time_is_that_of_every_moment() {
    let times: Vec<f64> = (0..=1000).map(|step| f64::from(step) / 1000.0).collect();
    let sine =
        |size: f64| -> Vec<f64> { times.iter().map(|time| size * (std::f64::consts::TAU * time).sin()).collect() };
    let mut curves = curves(Axis::Time(times.clone()), [("OUT", Values::Real(sine(2.0)))]);
    curves.currents.insert("R1.1".into(), Values::Real(sine(0.5)));
    curves.currents.insert("R1.2".into(), Values::Real(sine(-0.5)));
    let power = || Subject::Power(vec![pin("R1.1", Some("OUT")), pin("R1.2", Some("GND"))]);
    close(value(&find(&curves, power(), Reading::Average), Unit::Watts), 0.5, 1e-5);
    close(value(&find(&curves, power(), Reading::Highest), Unit::Watts), 1.0, 1e-9);
}

#[test]
fn t_meter_06_a_measurement_without_a_value_says_why() {
    let at_time = || Reading::AtTime { time: quantity(1e-3) };
    for (subject, expected) in [
        (at("LOOSE"), NoValue::NetIsHeld),
        (between("OUT", "LOOSE"), NoValue::NetIsHeld),
        (Subject::Power(vec![pin("R1.1", Some("LOOSE"))]), NoValue::NetIsHeld),
        (Subject::NotSimulated, NoValue::NotSimulated),
        (at("OTHER"), NoValue::NotRecorded),
        (Subject::Current(pin("R1.1", None)), NoValue::NotRecorded),
    ] {
        assert_eq!(find(&rc(), subject.clone(), at_time()).outcome, expected.into(), "{subject:?}");
    }
    assert_eq!(find(&rc(), at("OUT"), Reading::AtRest).outcome, NoValue::NotRecorded.into());
}
