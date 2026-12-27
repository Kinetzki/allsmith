//! T-DECK-17: a second way to the state at rest, for circuits with which the simulator alone can be wrong.

use std::sync::Arc;

use allsmith_deck_writer::{SwitchedOn, write};
use allsmith_electronics_model::{
    Behavior, Calculation, ComponentSimulation, DataSheet, SimulationModel, Start, TestSetup, testing::Sample,
};
use allsmith_simulation_state::Voltages;

use crate::{
    at_rest,
    models::{follower, from_values, regulated, sample, with_model},
    quantity, rc, state, supply,
};

fn over_frequency() -> Calculation {
    let (from, to) = (quantity(1.0), quantity(1e5));
    Calculation::OverFrequency { from, to, points_per_decade: 20, input: "supply".into() }
}

fn over_time(start: Start) -> Calculation {
    Calculation::OverTime { duration: quantity(5e-3), start, largest_step: None }
}

/// Transistors with the emitter or source at 0 V, each with the base or gate at the output of the one before.
fn ring(transistors: &[&str], model: &SimulationModel) -> Sample {
    let symbol = if model.name == "mosfet" { "Q_NMOS" } else { "BC847" };
    let sample = sample().with(symbol, transistors);
    let sample = transistors.iter().fold(sample, |sample, reference| with_model(sample, reference, model));
    let next = transistors.iter().cycle().skip(1);
    let nets = transistors.iter().zip(next).enumerate();
    nets.fold(sample.connect("VIN", &[]), |sample, (index, (one, next))| {
        let net = if index == 0 { "VIN".to_owned() } else { format!("N{index}") };
        sample.connect(&net, &[(one, "2"), (next, "1")]).connect("GND", &[(one, "3")])
    })
}

fn second_way(sample: &Sample) -> Option<SwitchedOn> {
    write(&state(sample), &at_rest()).unwrap().switched_on
}

/// For each time, without the last one, which is only less exact than the one before. That one is without a push.
fn texts(switched_on: &SwitchedOn) -> Vec<Vec<String>> {
    let mut all: Vec<Vec<String>> = switched_on.texts().collect();
    for texts in &mut all {
        let coarser = texts.pop().unwrap();
        assert_eq!(coarser, texts.last().unwrap().replace(" trtol=1\n", " trtol=1 chgtol=1e-12\n"));
        let has_push: Vec<bool> = texts.iter().map(|text| text.contains("\nvpush ")).collect();
        assert!(has_push == [false] || has_push == [true, true, false], "{texts:?}");
    }
    all
}

#[test]
fn t_deck_17_what_can_have_several_states_gets_a_second_way() {
    let amplifier = |copies: usize| {
        let sample = with_model(sample().with("LM358", &["U1"]), "U1", &from_values("op amp"));
        let mut sample = sample.connect("VIN", &[("U1", "8")]).connect("GND", &[("U1", "4")]);
        let component = Arc::make_mut(&mut sample.circuit.components[0]);
        let Some(ComponentSimulation::Model { copies: all, .. }) = &mut component.simulation else { panic!() };
        all.truncate(copies);
        sample
    };
    let from_file = follower("REG");
    let [regulator, transistor] = ["linear regulator", "bipolar transistor"].map(from_values);
    let [two_pushes, no_push] = [Some(3), Some(1)];
    for (what, sample, expected) in [
        ("resistor and capacitor", rc(), None),
        ("a model from a file, which can have anything inside", regulated(&from_file), no_push),
        ("a regulator of data sheet values", regulated(&regulator), None),
        ("a transistor", ring(&["Q1"], &transistor), None),
        ("two transistors", ring(&["Q1", "Q2"], &transistor), two_pushes),
        ("an op-amp", amplifier(1), no_push),
        ("a double op-amp", amplifier(2), two_pushes),
    ] {
        let found = second_way(&sample).map(|switched_on| texts(&switched_on)[0].len());
        assert_eq!(found, expected, "{what}");
    }
}

#[test]
fn t_deck_17_only_a_calculation_that_begins_at_rest_gets_it() {
    let written = |model: &SimulationModel, calculation: Calculation| {
        write(&state(&regulated(model)), &TestSetup { calculation, ..at_rest() }).unwrap()
    };
    for (calculation, begins_there) in [
        (Calculation::AtRest, Some(false)),
        (over_frequency(), Some(true)),
        (over_time(Start::AtRest), Some(true)),
        (over_time(Start::FromZero), None),
    ] {
        let deck = written(&follower("REG"), calculation.clone());
        assert_eq!(deck.switched_on.map(|switched_on| switched_on.is_start), begins_there, "{calculation:?}");
    }
}

#[test]
fn t_deck_17_everything_is_switched_on_for_longer_and_longer() {
    let setup = TestSetup { calculation: over_frequency(), ..at_rest() };
    let deck = write(&state(&regulated(&follower("REG"))), &setup).unwrap();
    let switched_on = deck.switched_on.as_ref().unwrap();
    let texts: Vec<String> = texts(switched_on).concat();
    let ends: Vec<&str> = texts.iter().map(|text| text.lines().rev().nth(1).unwrap()).collect();
    let expected = [
        ".tran 1e-5 2e-2 1.5e-2 1e-5 uic",
        ".tran 1e-4 2e-1 1.5000000000000002e-1 1e-4 uic",
        ".tran 1e-3 2e0 1.5e0 1e-3 uic",
        ".tran 1e-2 2e1 1.5e1 1e-2 uic",
        ".tran 1e-1 2e2 1.5e2 1e-1 uic",
        ".tran 1e0 2e3 1.5e3 1e0 uic",
    ];
    assert_eq!(ends, expected);
    let before = "\nx1 0 n2 n1 m1\nv1 n2 0 dc 5e0\n.temp 2.7e1\n.options method=gear trtol=1\n.tran ";
    assert!(texts[0].contains(before), "{}", texts[0]);
    assert!(!texts[0].contains(".save"), "everything is recorded: {}", texts[0]);

    let voltages = [("n1", 3.3), ("x1.x1.gate", -0.5), ("x1.x1.a)\n.control", 1.0), ("push", 0.0)];
    let voltages = Voltages(voltages.map(|(name, volts)| (name.to_owned(), volts)).into());
    let beginning = "\n.nodeset v(n1)=3.3e0\n.nodeset v(x1.x1.gate)=-5e-1\n";
    let check = switched_on.at_rest_from(&voltages);
    assert!(check.ends_with(&format!("{beginning}.op\n.end\n")), "{check}");
    let calculation = deck.starting_from(&voltages);
    assert!(calculation.ends_with(&format!(".ac dec 20 1e0 1e5{beginning}.end\n")), "{calculation}");
}

/// What the texts with a push have more than the one without: the first line, and the others.
fn pushes(texts: &[String]) -> Vec<(&str, Vec<&str>)> {
    let (plain, pushed) = texts.split_last().unwrap();
    let (circuit, calculation) = plain.split_once(".options").unwrap();
    let pushes = pushed.iter().map(|text| text.strip_prefix(circuit).unwrap().strip_suffix(calculation).unwrap());
    let lines = pushes.map(|push| push.strip_suffix(".options").unwrap().split_once('\n').unwrap());
    lines.map(|(source, others)| (source, others.lines().collect())).collect()
}

#[test]
fn t_deck_17_a_push_takes_two_equal_parts_out_of_the_balance() {
    let switched_on = second_way(&ring(&["Q1", "Q2"], &from_values("bipolar transistor"))).unwrap();
    for (index, texts) in texts(&switched_on).iter().enumerate() {
        let pushes = pushes(texts);
        let expected = [
            "gpush1 0 n1 push 0 1e-9",
            "cstray1 n1 0 1e-13",
            "gpush2 0 n2 push 0 1.5000000000000002e-9",
            "cstray2 n2 0 1e-13",
        ];
        assert!(pushes.iter().all(|(_, parts)| *parts == expected), "{pushes:?}");
        for ((source, _), first_step) in pushes.iter().zip([1e-12, 5e-7]) {
            let points = source.strip_prefix("vpush push 0 pwl(").unwrap().strip_suffix(')').unwrap();
            let points: Vec<f64> = points.split(' ').map(|number| number.parse().unwrap()).collect();
            let points: Vec<[f64; 2]> = points.chunks(2).map(|point| [point[0], point[1]]).collect();
            assert!(points.windows(2).all(|pair| pair[0][0] < pair[1][0]), "{source}");
            // Where it is off, it begins at 0 V and ends there.
            let parts: Vec<&[[f64; 2]]> =
                points.split(|point| point[1] == 0.0).filter(|part| !part.is_empty()).collect();
            assert_eq!(parts.len(), index + 1, "one push for each time so far: {source}");
            for (part, time) in parts.iter().zip([0.02, 0.2, 2.0, 20.0, 200.0, 2000.0]) {
                assert!(part.iter().all(|point| point[1] == 1.0), "{source}");
                let after = |point: &[f64; 2]| point[0] / time - 0.5;
                assert!((after(&part[0]) / first_step - 1.0).abs() < 1e-3, "{source}");
                // Behind the last short step the simulator would take shorter ones by itself.
                let last = after(&part[part.len() - 2]);
                assert!((2.5e-3..3e-3).contains(&last), "{source}");
                assert!(after(&part[part.len() - 1]) < 0.15, "it is over before anything is recorded: {source}");
            }
        }
    }
}

#[test]
fn t_deck_17_a_gate_without_capacitance_gets_the_least_of_a_real_one() {
    let transistor = |capacitance: Option<f64>| {
        let mut model = from_values("mosfet");
        let Behavior::DataSheet(DataSheet::Mosfet { on_resistance, input_capacitance, .. }) = &mut model.behavior
        else {
            panic!("{model:?}")
        };
        (*on_resistance, *input_capacitance) = (quantity(2.0), capacitance.map(quantity));
        model
    };
    let gates = |model: &SimulationModel| {
        let texts = texts(&second_way(&ring(&["Q1", "Q2"], model)).unwrap()).swap_remove(0);
        let gates = |(_, parts): &(&str, Vec<&str>)| parts.iter().map(|part| (*part).to_owned()).skip(4).collect();
        let [quick, gentle]: [Vec<String>; 2] = [0, 1].map(|index| gates(&pushes(&texts)[index]));
        assert_eq!(quick, gentle);
        quick
    };
    assert_eq!(gates(&transistor(None)), ["cgate1 n1 0 2.5e-12", "cgate2 n2 0 2.5e-12"]);
    assert!(gates(&transistor(Some(2e-9))).is_empty());
}

#[test]
fn t_deck_17_while_it_is_switched_on_every_source_keeps_its_first_value() {
    let mut source = supply("VIN", 5.0);
    let signal = serde_json::json!({ "voltage": { "type": "sine", "offset": 1, "amplitude": 2, "frequency": 1000 } });
    source.gives = serde_json::from_value(signal).unwrap();
    let setup = TestSetup { sources: vec![source], calculation: over_time(Start::AtRest), ..at_rest() };
    let deck = write(&state(&regulated(&follower("REG"))), &setup).unwrap();
    assert!(deck.text.contains("\nv1 n2 0 dc 1e0 sin(1e0 2e0 1e3)\n"), "{}", deck.text);
    let texts = texts(&deck.switched_on.unwrap()).concat();
    assert!(texts[0].contains("\nv1 n2 0 dc 1e0\n"), "{}", texts[0]);
}
