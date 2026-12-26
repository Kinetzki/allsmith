//! With the real simulator, as the build put it beside this program.

use std::sync::Arc;

use allsmith_session::ErrorCode;
use allsmith_simulation_jobs::JobState;
use allsmith_simulation_state::{Outcome, Unit};
use allsmith_simulator_client::SimulatorProgram;

use crate::bench::{Bench, supply, switched_on};

fn bench() -> Bench {
    Bench::new(Arc::new(SimulatorProgram::beside_current_exe().unwrap()))
}

fn output(state: &JobState) -> f64 {
    let JobState::Done { measurements } = state else { panic!("{state:?}") };
    let Outcome::Value { value, unit: Unit::Volts } = measurements[0].outcome else { panic!("{measurements:?}") };
    value
}

#[test]
fn t_seam_62_the_real_simulator_finds_the_voltage_of_the_rc_circuit() {
    let end = bench().simulate(switched_on());
    let expected = 5.0 * (1.0 - (-1.0f64).exp());
    let volts = output(&end.state);
    assert!((volts / expected - 1.0).abs() < 1e-3, "{volts}");
}

#[test]
fn t_seam_62_a_circuit_without_a_solution_names_the_place() {
    let mut setup = switched_on();
    setup.sources.push(supply("other", "OUT", None, 3.0));
    setup.sources.push(supply("third", "VIN", Some("OUT"), 1.0));
    let JobState::Failed { error } = bench().simulate(setup).state else { panic!("it has a solution") };
    assert_eq!(error.code, ErrorCode::NoSolution, "{error}: {}", error.details);
    let places = error.details["places"].as_array().unwrap();
    assert!(places.iter().any(|place| place.as_str().unwrap().starts_with("source ")), "{places:?}");
}
