//! Measurements in curves that are worked out here.

use allsmith_curve_meter::measure;
use allsmith_electronics_model::{Measurement, NetName, Place, Reading};
use allsmith_simulation_state::{Axis, Basis, Curves, NoValue, Outcome, Voltages};

/// 5 V are switched on at 1 kΩ and 1 µF. The steps are uneven, as those of the simulator.
fn rc() -> Curves {
    let times: Vec<f64> = (0..=2000).map(|step| 5e-3 * (f64::from(step) / 2000.0).powf(1.2)).skip(1).collect();
    let out = times.iter().map(|time| 5.0 * (1.0 - (-time / 1e-3).exp())).collect();
    let vin = vec![5.0; times.len()];
    let nets = [("OUT", out), ("VIN", vin), ("LOOSE", vec![0.0; times.len()])];
    let nets = nets.map(|(name, values)| (name.into(), Voltages::Real(values)));
    Curves { axis: Axis::Time(times), nets: nets.into_iter().collect() }
}

fn basis() -> Basis {
    Basis { zero: "GND".into(), left_out: Vec::new(), held: vec!["LOOSE".into()], nothing_to_simulate: 0 }
}

fn at(net: &str) -> Place {
    Place::Net(NetName::new(net))
}

fn outcome(curves: &Curves, plus: &str, minus: Option<&str>, value: Reading) -> Outcome {
    let measurement = Measurement { name: "output".into(), plus: at(plus), minus: minus.map(at), value };
    let [measured] = &measure(curves, &basis(), &[measurement])[..] else { panic!("one for each") };
    assert_eq!(measured.name, "output");
    measured.outcome.clone()
}

fn at_time(plus: &str, minus: Option<&str>, time: f64) -> Outcome {
    outcome(&rc(), plus, minus, Reading::AtTime { time: time.try_into().unwrap() })
}

fn close_to(outcome: &Outcome, expected: f64) -> bool {
    matches!(outcome, Outcome::Volts(volts) if (volts - expected).abs() < 1e-5)
}

#[test]
fn t_meter_01_the_value_at_a_time() {
    let expected = 5.0 * (1.0 - (-1.0f64).exp());
    assert!((expected - 3.1606).abs() < 1e-4);
    assert!(close_to(&at_time("OUT", None, 1e-3), expected));
    assert!(close_to(&at_time("OUT", Some("GND"), 1e-3), expected));
    assert!(close_to(&at_time("OUT", Some("VIN"), 1e-3), expected - 5.0));

    let few = Curves {
        axis: Axis::Time(vec![1.0, 2.0, 4.0]),
        nets: [("OUT".into(), Voltages::Real(vec![1.0, 3.0, 2.0]))].into_iter().collect(),
    };
    for (time, volts) in [(1.0, 1.0), (1.5, 2.0), (2.0, 3.0), (3.0, 2.5), (4.0, 2.0)] {
        let found = outcome(&few, "OUT", None, Reading::AtTime { time: f64::try_into(time).unwrap() });
        assert_eq!(found, Outcome::Volts(volts), "{time}");
    }
    for time in [0.9, 4.1] {
        let found = outcome(&few, "OUT", None, Reading::AtTime { time: f64::try_into(time).unwrap() });
        assert_eq!(found, Outcome::NoValue(NoValue::OutsideTheSimulation), "{time}");
    }
}

#[test]
fn the_value_at_rest() {
    let nets = [("OUT".into(), Voltages::Real(vec![4.2]))].into_iter().collect();
    let curves = Curves { axis: Axis::AtRest, nets };
    assert_eq!(outcome(&curves, "OUT", None, Reading::AtRest), Outcome::Volts(4.2));
    assert_eq!(outcome(&curves, "GND", Some("OUT"), Reading::AtRest), Outcome::Volts(-4.2));
}

#[test]
fn t_meter_06_a_measurement_without_a_value_says_why() {
    for (plus, minus) in [("LOOSE", None), ("OUT", Some("LOOSE"))] {
        assert_eq!(at_time(plus, minus, 1e-3), Outcome::NoValue(NoValue::NetIsHeld));
    }
    assert_eq!(at_time("OTHER", None, 1e-3), Outcome::NoValue(NoValue::NoSuchNet));
    assert_eq!(outcome(&rc(), "OUT", None, Reading::AtRest), Outcome::NoValue(NoValue::OtherCalculation));
}
