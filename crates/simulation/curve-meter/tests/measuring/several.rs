use allsmith_curve_meter::{Runs, spread};
use allsmith_electronics_model::Quantity;
use allsmith_simulation_state::{FoundIn, Measured, NoValue, Outcome, Spread, Unit};

use crate::quantity;

fn measured(outcome: Outcome, at_least: Option<f64>, at_most: Option<f64>) -> Measured {
    let [at_least, at_most]: [Option<Quantity>; 2] = [at_least, at_most].map(|limit| limit.map(quantity));
    let (name, without) = ("output".into(), vec!["U1".into()]);
    Measured { name, outcome, unit: Unit::Volts, at_least, at_most, passed: None, without }
}

/// Of one measurement.
fn together(first: &Measured, values: &[Option<f64>], begin_as_drawn: bool, are_all: bool) -> Measured {
    let values: Vec<Vec<Option<f64>>> = values.iter().map(|value| vec![*value]).collect();
    let runs = Runs { values: &values, begin_as_drawn, are_all };
    let [measured] = &spread(std::slice::from_ref(first), runs)[..] else { panic!("one for each") };
    measured.clone()
}

#[test]
fn t_meter_08_the_lowest_and_the_highest_value_with_their_runs() {
    let first = measured(Outcome::Value(2.5), Some(2.48), Some(2.52));
    let values = [Some(2.5), Some(2.53), Some(2.47), Some(2.51), Some(2.53)];
    let found = together(&first, &values, true, true);
    let [lowest, highest] = [(2.47, 3), (2.53, 2)].map(|(value, run)| FoundIn { value, run });
    let expected = Spread { lowest, highest, as_drawn: Some(2.5), passed: Some(2), without_value: 0 };
    assert_eq!(found, Measured { outcome: Outcome::Spread(expected), passed: Some(false), ..first.clone() });

    let Outcome::Spread(of_a_sweep) = together(&first, &values, false, true).outcome else { panic!("several") };
    assert_eq!(of_a_sweep, Spread { as_drawn: None, ..expected });
}

#[test]
fn t_meter_08_a_run_without_a_value_does_not_pass() {
    let first = measured(Outcome::Value(2.5), Some(2.0), None);
    let judged = |values: &[Option<f64>], are_all| {
        let found = together(&first, values, true, are_all);
        let Outcome::Spread(spread) = found.outcome else { panic!("{found:?}") };
        (found.passed, spread.passed, spread.without_value)
    };
    assert_eq!(judged(&[Some(2.5), Some(2.4)], true), (Some(true), Some(2), 0));
    assert_eq!(judged(&[Some(2.5), None, Some(2.4)], true), (Some(false), Some(2), 1));
    assert_eq!(judged(&[None, Some(2.5)], true), (Some(false), Some(1), 1));

    // Stopped after two of them: only what has gone wrong is certain.
    assert_eq!(judged(&[Some(2.5), Some(2.4)], false), (None, Some(2), 0));
    assert_eq!(judged(&[Some(2.5), Some(1.9)], false), (Some(false), Some(1), 0));

    let without_limits = measured(Outcome::Value(2.5), None, None);
    let found = together(&without_limits, &[Some(2.5), None], true, true);
    let Outcome::Spread(spread) = found.outcome else { panic!("{found:?}") };
    assert_eq!((found.passed, spread.passed, spread.without_value), (None, None, 1));
}

#[test]
fn t_meter_08_a_measurement_that_no_run_has_a_value_for_says_why() {
    let first = measured(NoValue::NeverReached.into(), Some(1e-3), None);
    let found = together(&first, &[None, None], true, true);
    assert_eq!(found, Measured { passed: Some(false), ..first.clone() });
    // The run that it was found in has none, but another one has.
    let found = together(&first, &[None, Some(2e-3)], true, true);
    let Outcome::Spread(spread) = found.outcome else { panic!("{found:?}") };
    let only = FoundIn { value: 2e-3, run: 2 };
    assert_eq!((spread.lowest, spread.highest, spread.as_drawn), (only, only, None));
}
