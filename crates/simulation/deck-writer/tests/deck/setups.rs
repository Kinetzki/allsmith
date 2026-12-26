use std::sync::Arc;

use allsmith_deck_writer::{DeckError, write};
use allsmith_doc_checks::DocError;
use allsmith_electronics_model::{Calculation, Point, Start, Supply, SupplyId, TestSetup, Turn, testing};

use crate::{at, at_rest, parts, quantity, rc, state, supply, switched_on, with_values};

/// A field and the change that makes it wrong.
type Case = (&'static str, fn(&mut TestSetup));

fn wrong_field(sample: &testing::Sample, setup: &TestSetup) -> String {
    match write(&state(sample), setup).unwrap_err() {
        DeckError::SetupInvalid(DocError::InvalidArgs { field, .. }) => field,
        other => panic!("{other}"),
    }
}

#[test]
fn t_deck_10_a_test_setup_that_does_not_fit_the_circuit_is_refused() {
    let sample = rc();
    let cases: [Case; 6] = [
        ("zero", |setup| setup.zero = Some("GNDA".into())),
        ("sources[0].plus", |setup| setup.sources[0].plus = at("VOUT")),
        ("sources[0].plus", |setup| setup.sources[0].plus = at("GND")),
        ("sources[0].minus", |setup| setup.sources[0].minus = Some(at("VOUT"))),
        ("measurements[0].plus", |setup| setup.measurements[0].plus = at("VOUT")),
        ("calculation.input", |setup| {
            setup.measurements.clear();
            setup.calculation = Calculation::OverFrequency {
                from: quantity(1.0),
                to: quantity(10.0),
                points_per_decade: 20,
                input: "other".into(),
            };
        }),
    ];
    for (field, change) in cases {
        let mut setup = switched_on();
        change(&mut setup);
        assert_eq!(wrong_field(&sample, &setup), field);
    }
}

#[test]
fn a303_the_net_at_0_volts_is_gnd_or_the_only_one_with_a_ground_symbol() {
    let mut sample = parts().with("R", &["R1"]).connect("VIN", &[("R1", "1")]).connect("0V", &[("R1", "2")]);
    sample = with_values(sample, &[("R1", "1k")]);
    assert_eq!(wrong_field(&sample, &at_rest()), "zero");
    let named = TestSetup { zero: Some("0V".into()), ..at_rest() };
    let expected = write(&state(&sample), &named).unwrap();

    let ground = |sample: &testing::Sample, net: &str| {
        let symbol = sample.symbol("GND").id;
        let at = Point::um(200_000, 200_000);
        Arc::new(Supply { id: SupplyId::new(), symbol, net: net.into(), at, turn: Turn::None, mirrored: false })
    };
    let first = ground(&sample, "0V");
    sample.page().supplies.push(first);
    assert_eq!(write(&state(&sample), &at_rest()).unwrap(), expected);
    let second = ground(&sample, "OTHER");
    sample.page().supplies.push(second);
    assert_eq!(wrong_field(&sample, &at_rest()), "zero");
}

#[test]
fn t_deck_15_too_many_steps_are_refused_with_what_would_fit() {
    let over = |duration: f64, step: f64| TestSetup {
        calculation: Calculation::OverTime {
            duration: quantity(duration),
            start: Start::AtRest,
            largest_step: Some(quantity(step)),
        },
        measurements: Vec::new(),
        sources: vec![supply("VIN", 5.0)],
        ..at_rest()
    };
    let deck = write(&state(&rc()), &over(1.0, 1e-6)).unwrap();
    assert!(deck.text.contains(".tran 1e-6 1e0 0 1e-6\n"));
    let error = write(&state(&rc()), &over(4.0, 1e-6)).unwrap_err();
    let DeckError::TooLarge { reason } = error else { panic!("{error}") };
    assert_eq!(
        reason,
        "with steps of 0.000001 s at most 2 s can be simulated, and for 4 s the steps have to be 0.000002 s or longer"
    );
}
