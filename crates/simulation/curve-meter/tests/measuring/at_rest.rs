use std::f64::consts::TAU;

use allsmith_curve_meter::{Settling, at_rest, is_same_state, settling};
use allsmith_simulation_state::{AtRest, Axis, Curves, Values};

use crate::{basis, curves, divider};

/// `OUT` at rest, and a net that nothing holds.
fn state(out: f64, loose: f64) -> Curves {
    curves(Axis::AtRest, [("OUT", Values::Real(vec![out])), ("LOOSE", Values::Real(vec![loose]))])
}

/// From 15 ms to 20 ms after everything was switched on.
fn times(points: usize) -> Vec<f64> {
    (0..points).map(|index| 0.015 + 0.005 * index as f64 / (points - 1) as f64).collect()
}

fn switched_on(times: Vec<f64>, out: Vec<f64>) -> Curves {
    let loose = (0..times.len()).map(|index| index as f64).collect();
    curves(Axis::Time(times), [("OUT", Values::Real(out)), ("LOOSE", Values::Real(loose))])
}

#[test]
fn t_meter_09_what_switching_on_leads_to_counts_when_the_simulator_says_something_else() {
    for (found, switched_on, expected, counts) in [
        (Some(3.3), 3.3, AtRest::BothWays, 3.3),
        (Some(3.32), 3.3, AtRest::BothWays, 3.32),
        (Some(1.01), 1.0, AtRest::BothWays, 1.01),
        (Some(0.99), 1.0, AtRest::BothWays, 0.99),
        (Some(-1.01), -1.0, AtRest::BothWays, -1.01),
        (Some(1.0101), 1.0, AtRest::SwitchedOnInstead, 1.0),
        (Some(0.526), 1.0, AtRest::SwitchedOnInstead, 1.0),
        (Some(3e-7), -1e-6, AtRest::BothWays, 3e-7),
        (Some(0.0), 3.3, AtRest::SwitchedOnInstead, 3.3),
        (Some(3.3), 0.0, AtRest::SwitchedOnInstead, 0.0),
        (None, 3.3, AtRest::OnlySwitchedOn, 3.3),
    ] {
        // What nothing holds is wherever the rounding errors take it.
        let (state, why) = at_rest(found.map(|volts| state(volts, 5.0)), state(switched_on, -40.0), &basis());
        assert_eq!(
            (why, &state.nets[&"OUT".into()]),
            (expected, &Values::Real(vec![counts])),
            "{found:?} {switched_on}"
        );
    }
}

#[test]
fn t_meter_09_a_circuit_that_still_changes_has_not_come_to_rest() {
    for (volts, has_settled) in [
        ([3.3, 3.3, 3.3], true),
        ([3.297, 3.299, 3.3], true),
        ([1.0, 1.0, 1.001], true),
        ([3.29, 3.3, 3.3], false),
        ([3.3, 0.0, 3.3], false),
        ([1e-6, -1e-6, 1e-6], true),
        ([0.0011, 0.001, 0.001], false),
    ] {
        // It has been anywhere before the last millisecond.
        let times = vec![0.015, 0.0171, 0.018_99, 0.0191, 0.0195, 0.02];
        let curves = switched_on(times, [&[0.0, -5.0, 9.0], &volts[..]].concat());
        let expected =
            if has_settled { Settling::AtRest(state(volts[2], 5.0)) } else { Settling::OnItsWay(vec!["OUT".into()]) };
        assert_eq!(settling(&curves, &basis()), expected, "{volts:?}");
    }
}

#[test]
fn t_meter_09_a_circuit_that_goes_up_and_down_for_good_never_comes_to_rest() {
    /// Around 2 V, by 1 V. `kept` is what is left of a swing after 5 ms.
    fn sine(periods: f64, kept: f64) -> Curves {
        let volt = |time: &f64| {
            let share = (time - 0.015) / 0.005;
            2.0 + kept.powf(share) * (TAU * periods * share).sin()
        };
        let times = times(2001);
        let out = times.iter().map(volt).collect();
        switched_on(times, out)
    }
    let small = |size: f64| {
        let mut curves = sine(20.0, 1.0);
        let Some(Values::Real(volts)) = curves.nets.get_mut(&"OUT".into()) else { panic!("{curves:?}") };
        volts.iter_mut().for_each(|volts| *volts = (*volts - 2.0) * size);
        curves
    };
    for (what, curves, swings) in [
        ("four periods", sine(4.0, 1.0), true),
        ("a hundred", sine(100.0, 1.0), true),
        ("more and more", sine(20.0, 3.0), true),
        ("less and less", sine(20.0, 0.97), false),
        ("too few to say", sine(1.5, 1.0), false),
        ("millivolts", small(1e-3), true),
        ("less than the simulator is sure of", small(1e-4), false),
    ] {
        let expected = |nets| if swings { Settling::Swings(nets) } else { Settling::OnItsWay(nets) };
        assert_eq!(settling(&curves, &basis()), expected(vec!["OUT".into()]), "{what}");
    }

    let square = (0..2001).map(|index| if index / 100 % 2 == 0 { 0.1 } else { 4.9 }).collect();
    assert_eq!(settling(&switched_on(times(2001), square), &basis()), Settling::Swings(vec!["OUT".into()]));
}

#[test]
fn t_meter_09_a_state_keeps_its_currents() {
    let Curves { nets, currents, .. } = divider();
    let twice = |values: &Values| match values {
        Values::Real(values) => Values::Real([&values[..], &values[..]].concat()),
        Values::Complex(_) => panic!("at rest nothing has two parts"),
    };
    let nets = nets.iter().map(|(net, volts)| (net.clone(), twice(volts))).collect();
    let currents = currents.iter().map(|(pin, amperes)| (pin.clone(), twice(amperes))).collect();
    let switched_on = Curves { axis: Axis::Time(vec![0.019, 0.02]), nets, currents };
    assert_eq!(settling(&switched_on, &basis()), Settling::AtRest(divider()));
}

#[test]
fn a_state_without_a_net_is_another_one() {
    assert!(is_same_state(&state(1.0, 0.0), &state(1.0, 0.0), &basis()));
    assert!(!is_same_state(&divider(), &curves(Axis::AtRest, [("OTHER", Values::Real(vec![0.0]))]), &basis()));
}
