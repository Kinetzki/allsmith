use allsmith_curve_meter::measure;
use allsmith_electronics_model::{ComponentId, Reading, TimeSpan};
use allsmith_simulation_state::{
    Asked, Axis, Basis, LeftOut, NoValue, Outcome, PartInBasis, Subject, Unit, Values, WhyLeftOut,
};

use crate::{asked, at, basis, between, curves, divider, measured, pin, quantity, rc, value};

fn within(asked: Asked, at_least: Option<f64>, at_most: Option<f64>) -> Asked {
    let mut asked = asked;
    asked.measurement.at_least = at_least.map(quantity);
    asked.measurement.at_most = at_most.map(quantity);
    asked
}

#[test]
fn t_meter_05_a_measurement_passes_at_its_limits_and_between_them() {
    for (at_least, at_most, expected) in [
        (None, None, None),
        (Some(2.5), None, Some(true)),
        (Some(2.51), None, Some(false)),
        (None, Some(2.5), Some(true)),
        (None, Some(2.49), Some(false)),
        (Some(2.5), Some(2.5), Some(true)),
        (Some(2.0), Some(3.0), Some(true)),
        (Some(3.0), Some(4.0), Some(false)),
    ] {
        let asked = within(asked(at("OUT"), Reading::AtRest), at_least, at_most);
        assert_eq!(measured(&divider(), asked).passed, expected, "{at_least:?} {at_most:?}");
    }
}

#[test]
fn t_meter_05_a_value_is_judged_as_it_is_shown() {
    let curves = curves(Axis::AtRest, [("OUT", Values::Real(vec![2.500_000_000_4]))]);
    let measured = measured(&curves, within(asked(at("OUT"), Reading::AtRest), None, Some(2.5)));
    assert_eq!((value(&measured, Unit::Volts), measured.passed), (2.5, Some(true)));
    assert_eq!((measured.at_least, measured.at_most), (None, Some(quantity(2.5))));
}

#[test]
fn t_meter_05_without_a_value_nothing_passes() {
    let held = within(asked(at("LOOSE"), Reading::Highest), Some(-1.0), None);
    assert_eq!(measured(&rc(), held).passed, Some(false));
    assert_eq!(measured(&rc(), asked(at("LOOSE"), Reading::Highest)).passed, None);

    // The simulation ends before this part of the time does.
    let mut incomplete = within(asked(at("OUT"), Reading::Highest), Some(0.0), None);
    incomplete.measurement.during = Some(TimeSpan { from: quantity(4e-3), to: Some(quantity(6e-3)) });
    let measured = measured(&rc(), incomplete);
    assert_eq!((measured.outcome, measured.passed), (NoValue::OutsideTheSimulation.into(), Some(false)));
}

#[test]
fn t_meter_06_a_measurement_beside_a_part_left_out_is_judged_and_names_it() {
    let left_out = |reference: &str, nets: &[&str]| LeftOut {
        part: PartInBasis { component: ComponentId::new(), reference: reference.into() },
        reason: WhyLeftOut::NoModel,
        nets: nets.iter().map(|net| (*net).into()).collect(),
    };
    let basis = Basis { left_out: vec![left_out("U1", &["GND", "OUT"]), left_out("U2", &["GND", "VIN"])], ..basis() };
    for (subject, expected) in [
        (at("OUT"), vec!["U1"]),
        (between("OUT", "VIN"), vec!["U1", "U2"]),
        (Subject::Current(pin("R1.1", Some("VIN"))), vec!["U2"]),
        (Subject::Power(vec![pin("R2.1", Some("OUT")), pin("R2.2", Some("GND"))]), vec!["U1"]),
    ] {
        let asked = within(asked(subject.clone(), Reading::AtRest), Some(-10.0), None);
        let [measured] = &measure(&divider(), &basis, &[asked])[..] else { panic!("one for each") };
        assert_eq!(measured.without, expected, "{subject:?}");
        assert_eq!(measured.passed, Some(true));
        assert!(matches!(measured.outcome, Outcome::Value(_)));
    }
}

#[test]
fn numbers_have_as_many_digits_as_the_simulator_is_sure_of() {
    let curves = curves(Axis::AtRest, [("OUT", Values::Real(vec![1.0 / 3.0]))]);
    let measured = measured(&curves, asked(at("OUT"), Reading::AtRest));
    assert_eq!(value(&measured, Unit::Volts), 0.333333);
}
