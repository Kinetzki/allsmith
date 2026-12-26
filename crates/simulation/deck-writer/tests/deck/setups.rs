use std::sync::Arc;

use allsmith_deck_writer::{DeckError, write};
use allsmith_doc_checks::DocError;
use allsmith_electronics_model::{
    Calculation, Demand, Load, Measurand, Place, Point, Quantity, Signal, Source, Start, Supplied, Supply, SupplyId,
    TestSetup, Turn, testing,
};

use crate::{at, at_rest, parts, quantity, rc, state, supply, switched_on, voltage, with_values};

/// A field and the change that makes it wrong.
type Case = (&'static str, fn(&mut TestSetup));

fn wrong(sample: &testing::Sample, setup: &TestSetup) -> (String, String) {
    match write(&state(sample), setup).unwrap_err() {
        DeckError::SetupInvalid(DocError::InvalidArgs { field, reason }) => (field, reason),
        other => panic!("{other}"),
    }
}

fn wrong_field(sample: &testing::Sample, setup: &TestSetup) -> String {
    wrong(sample, setup).0
}

fn pin(name: &str) -> Place {
    Place::Pin(name.into())
}

#[test]
fn t_deck_10_a_test_setup_that_does_not_fit_the_circuit_is_refused() {
    // Nothing is connected to R9.
    let sample = rc().with("R", &["R9"]).with("MCU", &["U1"]);
    let cases: [Case; 14] = [
        ("zero", |setup| setup.zero = Some("GNDA".into())),
        ("sources[0].plus", |setup| setup.sources[0].plus = at("VOUT")),
        ("sources[0].plus", |setup| setup.sources[0].plus = at("GND")),
        ("sources[0].minus", |setup| setup.sources[0].minus = Some(at("VOUT"))),
        ("sources[0].minus", |setup| setup.sources[0].minus = Some(pin("R7.1"))),
        ("sources[0].minus", |setup| setup.sources[0].minus = Some(pin("R1.3"))),
        ("sources[0].minus", |setup| setup.sources[0].minus = Some(pin("R9.1"))),
        ("sources[0].plus", |setup| setup.sources[0].minus = Some(pin("R1.1"))),
        ("loads[0].plus", |setup| {
            let draws = Demand::Current(quantity(1.0));
            setup.loads.push(Load { name: "lamp".into(), plus: at("VOUT"), minus: None, draws });
        }),
        ("currents[0]", |setup| setup.currents = vec!["R1.3".into()]),
        ("measurements[0].of.voltage.plus", |setup| setup.measurements[0].of = voltage(at("VOUT"))),
        ("measurements[0].of.current", |setup| setup.measurements[0].of = Measurand::Current("R7.1".into())),
        ("measurements[0].of.power", |setup| setup.measurements[0].of = Measurand::Power("R7".into())),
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
fn t_deck_10_a_refusal_says_what_there_is_instead() {
    let sample = rc().with("R", &["R9"]).with("MCU", &["U1"]);
    for (place, expected) in [
        (at("VOUT"), "the circuit has no net VOUT"),
        (pin("R7.1"), "the circuit has no component R7"),
        (pin("R1.3"), "R1 has no pin with the number 3"),
        (pin("r9.1"), "nothing is connected to R9.1"),
        (pin("U1.GND"), "needs the number of the pin. U1 has GND at U1.2, U1.5"),
        (pin("C1.2"), "must be in another net than its other end, which is in GND"),
    ] {
        let mut setup = at_rest();
        setup.sources[0].plus = place;
        assert_eq!(wrong(&sample, &setup), ("sources[0].plus".into(), expected.into()));
    }
}

fn also(setup: &mut TestSetup, plus: &str, minus: Option<&str>, gives: Supplied, inner_resistance: Option<f64>) {
    let (plus, minus) = (at(plus), minus.map(at));
    let inner_resistance = inner_resistance.map(quantity);
    setup.sources.push(Source { name: "battery".into(), plus, minus, gives, inner_resistance });
}

#[test]
fn t_deck_11_two_voltage_sources_at_the_same_nets_are_refused_and_named() {
    let volts = || Supplied::Voltage(Signal::Constant { value: quantity(3.0) });
    let sample = with_values(rc().with("R", &["R2"]).connect("OUT", &[("R2", "1")]), &[("R2", "1k")]);
    let sample = sample.connect("GND", &[("R2", "2")]);
    for (plus, minus) in [("VIN", None), ("VIN", Some("GND")), ("GND", Some("VIN"))] {
        let mut setup = at_rest();
        also(&mut setup, plus, minus, volts(), None);
        let expected = "supply and battery both give a voltage between GND and VIN";
        assert_eq!(wrong(&sample, &setup), ("sources[1].plus".into(), expected.into()));
    }
    let amperes = Supplied::Current(Signal::Constant { value: quantity(3.0) });
    for (plus, gives, inner_resistance) in [("VIN", volts(), Some(1.0)), ("VIN", amperes, None), ("OUT", volts(), None)]
    {
        let mut setup = at_rest();
        also(&mut setup, plus, None, gives, inner_resistance);
        write(&state(&sample), &setup).unwrap();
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
fn t_deck_15_the_largest_step_follows_the_fastest_source() {
    let pulses = |edge: f64, width: f64, period: f64| Signal::Pulses {
        low: Quantity::ZERO,
        high: quantity(5.0),
        delay: Quantity::ZERO,
        rise: Some(quantity(edge)),
        fall: Some(quantity(edge)),
        width: Some(quantity(width)),
        period: Some(quantity(period)),
    };
    let sine = |frequency: f64| Signal::Sine {
        offset: Quantity::ZERO,
        amplitude: quantity(1.0),
        frequency: quantity(frequency),
    };
    let points = Signal::Points { points: vec![[quantity(1e-9), quantity(1.0)]] };
    for (signal, own, step) in [
        (Signal::Constant { value: quantity(5.0) }, None, "1e-3"),
        (points, None, "1e-3"),
        (sine(10.0), None, "1e-3"),
        (sine(1000.0), None, "2e-5"),
        (pulses(1e-9, 1e-3, 2e-3), None, "4e-5"),
        (sine(1000.0), Some(2e-3), "2e-3"),
    ] {
        let mut setup = at_rest();
        setup.sources[0].gives = Supplied::Voltage(signal);
        let largest_step = own.map(quantity);
        setup.calculation = Calculation::OverTime { duration: quantity(1.0), start: Start::AtRest, largest_step };
        let deck = write(&state(&rc()), &setup).unwrap();
        assert!(deck.text.ends_with(&format!("\n.tran {step} 1e0 0 {step}\n.end\n")), "{step}: {}", deck.text);
    }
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
