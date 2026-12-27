//! The curves that a finished simulation keeps.

use std::{sync::Arc, time::Duration};

use allsmith_ids::JobId;
use allsmith_session::ErrorCode;
use allsmith_simulation_jobs::{Curve, CurvesRequest, MissingCurve, Recorded, Shown};
use allsmith_simulation_state::Unit;
use allsmith_simulator_client::{SimulatorProgram, testing::FakeSimulator};

use crate::bench::{Bench, at_rest, switched_on};

fn net(name: &str) -> Recorded {
    Recorded::Net(name.into())
}

#[test]
fn a_simulation_at_rest_has_one_value_for_each_net() {
    let bench = Bench::new(Arc::new(FakeSimulator::at_rest(&[4.5, 5.0])));
    let job = bench.simulate(at_rest()).job;
    let shown = bench.jobs.curves(job, &CurvesRequest::default()).unwrap();
    let value =
        |name, volts| Curve { of: net(name), run: None, unit: Unit::Volts, is_held: false, shown: Shown::Value(volts) };
    assert_eq!((shown.axis, shown.curves), (None, vec![value("OUT", 4.5), value("VIN", 5.0)]));
}

#[test]
fn chosen_curves_are_thinned_in_the_chosen_part() {
    let bench = Bench::new(Arc::new(SimulatorProgram::beside_current_exe().unwrap()));
    let mut setup = switched_on();
    setup.currents = vec!["R1.1".into()];
    let job = bench.simulate(setup).job;
    let of = vec![Recorded::Current("R1.1".into()), net("OUT")];
    let twice = [&*of, &*of].concat();
    let request = CurvesRequest { of: twice, runs: Vec::new(), part: Some([1e-3, 2e-3]), points: 50 };
    let shown = bench.jobs.curves(job, &request).unwrap();
    assert_eq!(shown.axis, Some(Unit::Seconds));
    assert_eq!(shown.curves.iter().map(|curve| curve.of.clone()).collect::<Vec<_>>(), of);
    assert_eq!(shown.curves.iter().map(|curve| curve.unit).collect::<Vec<_>>(), [Unit::Amperes, Unit::Volts]);
    let points = shown.curves.iter().map(|curve| match &curve.shown {
        Shown::Points(points) => points,
        Shown::Value(value) => panic!("{value}"),
    });
    let [amperes, volts] = &points.collect::<Vec<_>>()[..] else { panic!("two curves") };
    assert!((20..=50).contains(&volts.len()), "{}", volts.len());
    assert_eq!([volts[0][0], volts[volts.len() - 1][0]], [1e-3, 2e-3]);
    // What does not drop at the resistor is at the capacitor.
    assert!((amperes[0][1] * 1e3 + volts[0][1] - 5.0).abs() < 1e-6, "{amperes:?}");

    let error = bench.jobs.curves(job, &CurvesRequest { part: Some([6e-3, 7e-3]), ..request.clone() }).unwrap_err();
    assert!(error.code == ErrorCode::InvalidArgs && error.message.contains("to 0.005"), "{error}");

    let not_there = [net("SDA"), net("GND"), Recorded::Current("R1.2".into())];
    let of = [&not_there[..], &[net("OUT")]].concat();
    let shown = bench.jobs.curves(job, &CurvesRequest { of, ..request }).unwrap();
    assert_eq!(shown.curves.len(), 1, "the others do not keep it back");
    let expected = ["no net SDA", "counts as 0 V", "`currents`"];
    for ((MissingCurve { of, reason }, wanted), words) in shown.missing.iter().zip(&not_there).zip(expected) {
        assert!(of == wanted && reason.contains(words), "{of:?}: {reason}");
    }
    assert_eq!(shown.missing.len(), 3);
}

#[test]
fn a_simulation_without_a_result_has_no_curves() {
    let bench = Bench::new(Arc::new(FakeSimulator::endless()));
    let curves = |job| bench.jobs.curves(job, &CurvesRequest::default()).unwrap_err();
    let job = bench.start(at_rest()).unwrap().job;
    assert!(curves(job).message.contains("not over"));
    bench.jobs.stop(job).unwrap();
    bench.wait(job);
    assert!(curves(job).message.contains("stopped"));
    assert_eq!(curves(JobId::new()).code, ErrorCode::NotFound);

    let damaged = |_: &str, _: &_| Ok(allsmith_simulator_client::Run { result: Some(Vec::new()), log: String::new() });
    let bench = Bench::new(Arc::new(FakeSimulator::new(damaged)));
    let job = bench.start(at_rest()).unwrap().job;
    bench.jobs.wait(job, Duration::from_secs(20)).unwrap();
    assert_eq!(bench.jobs.curves(job, &CurvesRequest::default()).unwrap_err().code, ErrorCode::SimulatorFailed);
}
