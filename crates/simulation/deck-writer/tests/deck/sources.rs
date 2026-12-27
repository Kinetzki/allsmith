use allsmith_deck_writer::write;
use allsmith_electronics_model::{Calculation, Demand, Load, Quantity, Signal, Source, Start, Supplied, TestSetup};
use allsmith_simulation_state::Named;

use crate::{at, at_rest, quantity, rc, state, switched_on};

fn source(gives: Supplied, inner_resistance: Option<f64>) -> Source {
    let inner_resistance = inner_resistance.map(quantity);
    Source { name: "supply".into(), plus: at("VIN"), minus: None, gives, inner_resistance }
}

/// Behind the resistor and the capacitor, and in front of the temperature.
fn written(setup: &TestSetup) -> Vec<String> {
    let text = write(&state(&rc()), setup).unwrap().text;
    text.lines().skip(3).take_while(|line| !line.starts_with(".temp")).map(str::to_owned).collect()
}

fn over_time(gives: Supplied) -> TestSetup {
    TestSetup { sources: vec![source(gives, None)], measurements: Vec::new(), ..switched_on() }
}

fn pulses(more: impl FnOnce(&mut [Option<Quantity>; 4])) -> Signal {
    let mut times = [None; 4];
    more(&mut times);
    let [rise, fall, width, period] = times;
    Signal::Pulses { low: quantity(-1.0), high: quantity(5.0), delay: quantity(1e-3), rise, fall, width, period }
}

#[test]
fn t_deck_02_each_kind_of_signal() {
    let points =
        |points: &[[f64; 2]]| Signal::Points { points: points.iter().map(|point| point.map(quantity)).collect() };
    let some = |value| Some(quantity(value));
    for (signal, expected) in [
        (Signal::Constant { value: quantity(5.0) }, "dc 5e0"),
        (
            Signal::Sine { offset: quantity(2.5), amplitude: quantity(1.0), frequency: quantity(1000.0) },
            "dc 2.5e0 sin(2.5e0 1e0 1e3)",
        ),
        (
            pulses(|times| *times = [some(1e-5), some(2e-5), some(1e-3), some(4e-3)]),
            "dc -1e0 pulse(-1e0 5e0 1e-3 1e-5 2e-5 1e-3 4e-3)",
        ),
        // An edge takes 1/1000 of the shortest of pulse, pause and usual step, which is 5 µs here.
        (
            pulses(|times| [times[2], times[3]] = [some(1e-6), some(4e-3)]),
            "dc -1e0 pulse(-1e0 5e0 1e-3 1e-9 1e-9 1e-6 4e-3)",
        ),
        (pulses(|times| times[0] = some(1e-3)), "dc -1e0 pwl(0 -1e0 1e-3 -1e0 2e-3 5e0)"),
        (
            pulses(|times| *times = [some(1e-3), some(2e-3), some(1e-3), None]),
            "dc -1e0 pwl(0 -1e0 1e-3 -1e0 2e-3 5e0 3e-3 5e0 5e-3 -1e0)",
        ),
        (points(&[[0.0, 1.0], [1e-3, 5.0]]), "dc 1e0 pwl(0e0 1e0 1e-3 5e0)"),
        (points(&[[1e-3, 5.0]]), "dc 5e0 pwl(0 5e0 1e-3 5e0)"),
    ] {
        assert_eq!(written(&over_time(Supplied::Voltage(signal.clone()))), [format!("v1 n2 0 {expected}")]);
        let current = written(&over_time(Supplied::Current(signal)));
        assert_eq!(current[0], format!("i1 0 n2 {expected}"), "it flows out of plus into the circuit");
    }
}

#[test]
fn t_deck_02_a_signal_without_time_has_the_value_that_it_begins_with() {
    let signal = pulses(|times| times[2] = Some(quantity(1e-3)));
    let mut setup = TestSetup { calculation: Calculation::AtRest, ..over_time(Supplied::Voltage(signal)) };
    assert_eq!(written(&setup), ["v1 n2 0 dc -1e0"]);
    setup.calculation = Calculation::OverFrequency {
        from: quantity(1.0),
        to: quantity(10.0),
        points_per_decade: 20,
        input: "supply".into(),
    };
    assert_eq!(written(&setup), ["v1 n2 0 dc -1e0 ac 1"]);
}

#[test]
fn t_deck_02_an_inner_resistance_stands_in_series() {
    let volts = Supplied::Voltage(Signal::Constant { value: quantity(9.0) });
    let setup = TestSetup { sources: vec![source(volts, Some(1.5))], ..at_rest() };
    assert_eq!(written(&setup), ["v1 inner1 0 dc 9e0", "rinner1 inner1 n2 1.5e0"]);
    let deck = write(&state(&rc()), &setup).unwrap();
    assert!(deck.basis.held.is_empty(), "it still holds its net");
    for name in ["v1", "inner1", "rinner1"] {
        assert_eq!(deck.names.find(name), Some(Named::Source("supply")));
    }
}

#[test]
fn t_deck_02_loads_draw_from_plus_to_minus() {
    let load = |name: &str, minus: Option<&str>, draws| Load {
        name: name.into(),
        plus: at("OUT"),
        minus: minus.map(at),
        draws,
    };
    let loads = vec![
        load("lamp", None, Demand::Current(quantity(0.02))),
        load("heater", Some("VIN"), Demand::Resistance(quantity(8.0))),
    ];
    let setup = TestSetup { loads, ..at_rest() };
    assert_eq!(written(&setup), ["v1 n2 0 dc 5e0", "iload1 n1 0 dc 2e-2", "rload2 n1 n2 8e0"]);
    let deck = write(&state(&rc()), &setup).unwrap();
    assert_eq!(deck.names.find("iload1"), Some(Named::Load("lamp")));
    assert_eq!(deck.names.find("rload2"), Some(Named::Load("heater")));
}

#[test]
fn t_deck_06_a_current_holds_no_net() {
    let amperes = Supplied::Current(Signal::Constant { value: quantity(1.0) });
    let setup = TestSetup { sources: vec![source(amperes, None)], ..at_rest() };
    let deck = write(&state(&rc()), &setup).unwrap();
    assert_eq!(deck.basis.held, ["OUT".into(), "VIN".into()], "a capacitor and a current do not hold them");
}

#[test]
fn t_deck_20_a_calculation_over_frequency_ends_where_it_was_asked_to() {
    for (from, to, points_per_decade, expected) in [
        (1.0, 1e5, 20, ".ac dec 20 1e0 1e5"),
        (20.0, 20e3, 20, ".ac dec 20 2e1 2e4"),
        (3.0, 30.0, 20, ".ac dec 20 3e0 3e1"),
        // The simulator makes its steps longer until they end there. With one more they get no longer than asked for.
        (100.0, 15e3, 10, ".ac dec 11 1e2 1.5e4"),
        (10.0, 100.5, 20, ".ac dec 21 1e1 1.005e2"),
        // Within a decade only equal steps end there. Compared with its frequency, the first one is the longest.
        (10.0, 95.0, 20, ".ac lin 71 1e1 9.5e1"),
        (10.0, 11.0, 1000, ".ac lin 45 1e1 1.1e1"),
        // Of two points the simulator only calculates the first.
        (1000.0, 1001.0, 20, ".ac lin 3 1e3 1.001e3"),
    ] {
        let calculation = Calculation::OverFrequency {
            from: quantity(from),
            to: quantity(to),
            points_per_decade,
            input: "supply".into(),
        };
        let text = write(&state(&rc()), &TestSetup { calculation, ..at_rest() }).unwrap().text;
        assert_eq!(text.lines().nth_back(1), Some(expected));
    }
}

#[test]
fn t_deck_15_recorded_currents_count_too() {
    let mut setup = at_rest();
    setup.calculation =
        Calculation::OverTime { duration: quantity(1.0), start: Start::AtRest, largest_step: Some(quantity(5e-7)) };
    write(&state(&rc()), &setup).expect("2 million steps of two nets take 48 MB");
    let many = (1..=100).map(|number| format!("R{number}")).collect::<Vec<_>>();
    let references: Vec<&str> = many.iter().map(String::as_str).collect();
    let mut sample = crate::parts().with("R", &references);
    for reference in &references {
        sample = sample.connect("VIN", &[(*reference, "1")]).connect("GND", &[(*reference, "2")]);
    }
    let values: Vec<_> = references.iter().map(|reference| (*reference, "1k")).collect();
    let state = state(&crate::with_values(sample, &values));
    write(&state, &setup).unwrap();
    setup.currents = references.iter().map(|reference| format!("{reference}.1")).collect();
    let error = write(&state, &setup).unwrap_err().to_string();
    assert!(error.starts_with("this would take too many steps: with steps of 0.0000005 s at most 0.6"), "{error}");
}
