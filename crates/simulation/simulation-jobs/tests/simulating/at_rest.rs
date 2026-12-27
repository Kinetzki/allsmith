//! T-SIMJOB-15: where the simulator alone can be wrong about the state at rest.

use std::{
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

use allsmith_electronics_model::{
    Calculation, ComponentSimulation, Quantity, Reading, Start, TestSetup, matching_pins,
    testing::{
        Sample,
        simulating::{model_from_file, regulator},
    },
};
use allsmith_session::{ErrorCode, SessionError};
use allsmith_simulation_jobs::{JobState, WhyStopped};
use allsmith_simulation_state::{AtRest, Outcome};
use allsmith_simulator_client::{
    Run, Simulator, SimulatorError, SimulatorProgram,
    testing::{FakeSimulator, at_rest as found, over_frequency, swinging, switched_on as switching},
};

use crate::{
    bench::{Bench, SOON, Slow, at_rest, quantity},
    less_exact::{self, ACCURACIES},
};

/// Regulators from `VIN` to `OUT` with a model that somebody else wrote.
fn regulated(references: &[&str]) -> Sample {
    modelled(references, &["e1 OUT GND IN GND 0.5"])
}

/// Reaches 2.5 V slowly. On the way, a voltage inside jumps by 1 V about 500 times, each time with this capacitance.
/// One such jump could still go well.
pub fn jumping(capacitance: &str) -> Sample {
    let capacitor = format!("c2 inner GND {capacitance}");
    let jumps = "b1 inner GND V={if(sin(300*V(slow,GND))>0,1,0)}";
    modelled(&["U1"], &["r1 IN slow 1k", "c1 slow GND 1u", jumps, &capacitor, "e1 OUT GND slow GND 0.5"])
}

fn modelled(references: &[&str], lines: &[&str]) -> Sample {
    let text = [&[".subckt REG GND IN OUT"], lines, &[".ends REG"]].concat();
    let model = model_from_file("REG", &["GND", "IN", "OUT"], &text);
    let mut sample = Sample::new();
    sample.symbols.push(Arc::new(regulator()));
    let sample = sample.with("AMS1117-3.3", references);
    let nets = [("GND", "1"), ("OUT", "2"), ("VIN", "3")];
    let mut sample = nets.into_iter().fold(sample, |sample, (net, pin)| {
        let pins: Vec<(&str, &str)> = references.iter().map(|reference| (*reference, pin)).collect();
        sample.connect(net, &pins)
    });
    let copies = matching_pins(&model, &regulator()).unwrap();
    for component in &mut sample.circuit.components {
        let copies = copies.clone();
        Arc::make_mut(component).simulation = Some(ComponentSimulation::Model { model: model.id, copies });
    }
    sample.simulation_models.push(Arc::new(model));
    sample
}

/// What the simulator is asked for, by a part of the text.
const BY_ITSELF: &str = "\n.save v(n2)\n.op\n";
const NEARBY: &str = "\n.nodeset v(n2)=";
const FOR: [&str; 6] = [" 2e-2 ", " 2e-1 ", " 2e0 ", " 2e1 ", " 2e2 ", " 2e3 "];
const PUSHED: &str = "\nvpush ";
const LESS_EXACT: &str = ACCURACIES[1];

type Answer = Result<Run, SimulatorError>;

fn result(result: Vec<u8>) -> Answer {
    Ok(Run { result: Some(result), log: String::new() })
}

fn gives_up() -> Answer {
    Ok(Run { result: None, log: "Warning: singular matrix:  check node n1\n".into() })
}

/// The steps on the way there get too short.
fn stuck() -> Answer {
    Ok(less_exact::gives_up(1))
}

/// At rest, with this voltage at `OUT`.
fn at(volts: f64) -> Answer {
    result(found(&[volts, 5.0]))
}

fn settled(volts: f64) -> Answer {
    result(switching(&[[volts, volts], [5.0, 5.0]]))
}

/// Still on its way at the end.
fn changing() -> Answer {
    result(switching(&[[2.0, 2.5], [5.0, 5.0]]))
}

/// Gives these answers one after the other, each to a text that has to contain this.
fn answering(sample: Sample, answers: Vec<(&'static str, Answer)>) -> (Bench, Arc<FakeSimulator>) {
    let answers = Mutex::new(answers.into_iter());
    let simulator = Arc::new(FakeSimulator::new(move |circuit, _| {
        let (part, answer) = answers.lock().unwrap().next().unwrap_or_else(|| panic!("nobody expected {circuit}"));
        assert!(circuit.contains(part), "{part}: {circuit}");
        answer
    }));
    (Bench::with(sample, simulator.clone()), simulator)
}

/// Has the state of one regulator simulated, for which the simulator is asked as often as there are answers.
fn simulate(setup: TestSetup, answers: Vec<(&'static str, Answer)>) -> (JobState, Vec<String>) {
    let count = answers.len();
    let (bench, simulator) = answering(regulated(&["U1"]), answers);
    let state = bench.simulate(setup).state;
    let circuits = simulator.circuits();
    assert_eq!(circuits.len(), count, "{state:?}");
    (state, circuits)
}

fn done(state: &JobState) -> (f64, Option<AtRest>) {
    let JobState::Done { measurements, at_rest, .. } = state else { panic!("{state:?}") };
    let Outcome::Value(volts) = measurements[0].outcome else { panic!("{state:?}") };
    (volts, *at_rest)
}

fn failed(state: JobState) -> SessionError {
    let JobState::Failed { error } = state else { panic!("{state:?}") };
    error
}

#[test]
fn t_simjob_15_at_rest_the_result_says_which_way_counted() {
    for (answers, expected) in [
        (vec![(BY_ITSELF, at(2.51)), (FOR[0], settled(2.5))], (2.51, AtRest::BothWays)),
        (vec![(BY_ITSELF, at(0.0)), (FOR[0], settled(2.5)), (NEARBY, at(2.5))], (2.5, AtRest::SwitchedOnInstead)),
        (vec![(BY_ITSELF, gives_up()), (FOR[0], settled(2.5)), (NEARBY, at(2.5))], (2.5, AtRest::OnlySwitchedOn)),
        (vec![(BY_ITSELF, gives_up()), (FOR[0], settled(2.5)), (NEARBY, gives_up())], (2.5, AtRest::OnlySwitchedOn)),
        (vec![(BY_ITSELF, at(2.51)), (FOR[0], stuck()), (LESS_EXACT, settled(2.5))], (2.51, AtRest::BothWays)),
        (vec![(BY_ITSELF, at(2.6)), (FOR[0], stuck()), (LESS_EXACT, stuck())], (2.6, AtRest::Unconfirmed)),
        (vec![(BY_ITSELF, at(2.6)), (FOR[0], Err(SimulatorError::TooLate))], (2.6, AtRest::Unconfirmed)),
    ] {
        assert_eq!(done(&simulate(at_rest(), answers).0), (expected.0, Some(expected.1)));
    }
}

#[test]
fn t_simjob_15_with_the_real_simulator_the_way_there_may_be_less_exact() {
    let real = SimulatorProgram::beside_current_exe().unwrap();
    let simulator = Arc::new(FakeSimulator::new(move |circuit, stop| real.run(circuit, SOON, stop)));
    let state = Bench::with(jumping("20f"), simulator.clone()).simulate(at_rest()).state;
    let (volts, at_rest) = done(&state);
    assert!((volts - 2.5).abs() < 1e-3, "{volts}");
    assert_eq!(at_rest, Some(AtRest::BothWays));
    let circuits = simulator.circuits();
    let asked_for = [BY_ITSELF, ACCURACIES[0], LESS_EXACT];
    assert_eq!(circuits.len(), asked_for.len());
    assert!(circuits.iter().zip(asked_for).all(|(circuit, part)| circuit.contains(part)), "{circuits:?}");
}

#[test]
fn t_simjob_15_a_slow_circuit_gets_more_time() {
    let on_its_way = |times: usize| FOR.into_iter().take(times).map(|time| (time, changing()));
    let by_itself = |volts: f64| [(BY_ITSELF, at(volts))].into_iter();

    let answers = by_itself(2.5).chain(on_its_way(5)).chain([(FOR[5], settled(2.5))]).collect();
    assert_eq!(done(&simulate(at_rest(), answers).0), (2.5, Some(AtRest::BothWays)));

    // A large capacitor has hardly begun to lose its voltage, and the simulator does not find such a state.
    let too_early = [(FOR[0], settled(2.5)), (NEARBY, at(0.0)), (FOR[1], changing()), (FOR[2], settled(0.0))];
    let answers = by_itself(0.0).chain(too_early).collect();
    assert_eq!(done(&simulate(at_rest(), answers).0), (0.0, Some(AtRest::BothWays)));

    // It is on its way to somewhere, but not there yet.
    let answers = by_itself(0.0).chain(on_its_way(6)).chain([(NEARBY, at(3.0))]).collect();
    assert_eq!(done(&simulate(at_rest(), answers).0), (3.0, Some(AtRest::Unconfirmed)));
    let given_up = [(FOR[2], stuck()), (LESS_EXACT, stuck()), (NEARBY, at(3.0))];
    let answers = by_itself(0.0).chain(on_its_way(2)).chain(given_up).collect();
    assert_eq!(done(&simulate(at_rest(), answers).0), (3.0, Some(AtRest::Unconfirmed)));

    // Even after the longest time it stays where the simulator finds nothing.
    let always = FOR.into_iter().flat_map(|time| [(time, settled(2.5)), (NEARBY, at(0.0))]);
    let state = simulate(at_rest(), by_itself(0.0).chain(always).collect()).0;
    assert_eq!(done(&state), (2.5, Some(AtRest::SwitchedOnInstead)));
}

#[test]
fn t_simjob_15_a_circuit_that_never_settles_has_no_state_at_rest() {
    let on_its_way = FOR.into_iter().map(|time| (time, changing()));
    let longest = [(BY_ITSELF, at(2.5))].into_iter().chain(on_its_way).chain([(NEARBY, gives_up())]).collect();
    let up_and_down = || result(swinging(&[[0.1, 4.9], [5.0, 5.0]]));
    let less_exactly = vec![(BY_ITSELF, at(2.5)), (FOR[0], stuck()), (LESS_EXACT, up_and_down())];
    for (answers, reason) in [
        (vec![(BY_ITSELF, at(2.5)), (FOR[0], up_and_down())], "voltage at OUT goes up and down without end"),
        (less_exactly, "goes up and down without end. Simulate it over time instead, beginning from zero"),
        (longest, "voltage at OUT still changes after a long time"),
        (vec![(BY_ITSELF, gives_up()), (FOR[0], stuck()), (LESS_EXACT, stuck())], "found no solution"),
    ] {
        let error = failed(simulate(at_rest(), answers).0);
        assert_eq!((error.code, &error.details["places"]), (ErrorCode::NoSolution, &serde_json::json!(["OUT"])));
        assert!(error.message.contains(reason), "{error}");
    }
}

#[test]
fn t_simjob_15_two_parts_are_pushed_out_of_the_balance() {
    let run = |answers: Vec<(&'static str, Answer)>| {
        let (bench, simulator) = answering(regulated(&["U1", "U2"]), answers);
        (done(&bench.simulate(at_rest()).state), simulator.circuits())
    };
    let pushed = vec![(BY_ITSELF, at(2.4)), (PUSHED, settled(0.1)), (NEARBY, at(0.1))];
    assert_eq!(run(pushed).0, (0.1, Some(AtRest::SwitchedOnInstead)));

    // Not every model can follow the push, and some can follow none.
    let gentler = vec![(BY_ITSELF, at(2.4)), (PUSHED, stuck()), (PUSHED, settled(0.1)), (NEARBY, at(0.1))];
    assert_eq!(run(gentler).0, (0.1, Some(AtRest::SwitchedOnInstead)));
    let without = vec![(BY_ITSELF, at(2.5)), (PUSHED, stuck()), (PUSHED, stuck()), (FOR[0], settled(2.5))];
    let (found, circuits) = run(without);
    assert_eq!(found, (2.5, Some(AtRest::BothWays)));
    assert!(circuits[1].contains(FOR[0]) && circuits[1] != circuits[2], "{circuits:?}");
    assert!(!circuits[3].contains(PUSHED), "{}", circuits[3]);

    let too_long = vec![(BY_ITSELF, at(2.5)), (PUSHED, Err(SimulatorError::TooLate))];
    assert_eq!(run(too_long).0, (2.5, Some(AtRest::Unconfirmed)));
}

fn over(calculation: Calculation, value: Reading) -> TestSetup {
    let mut setup = at_rest();
    setup.calculation = calculation;
    setup.measurements[0].value = value;
    setup
}

/// How much of `VIN` is at `OUT`.
fn gain() -> TestSetup {
    let [from, to]: [Quantity; 2] = [1.0, 10.0].map(quantity);
    let calculation = Calculation::OverFrequency { from, to, points_per_decade: 1, input: "supply".into() };
    over(calculation, Reading::Gain { frequency: from })
}

#[test]
fn t_simjob_15_over_frequency_the_calculation_begins_where_switching_on_leads_to() {
    const CALCULATED: &str = "\n.ac ";
    let calculated = || result(over_frequency(&[0.5, 1.0]));
    let answers = vec![(FOR[0], settled(2.5)), (NEARBY, at(2.51)), (CALCULATED, calculated())];
    let (state, circuits) = simulate(gain(), answers);
    let (decibels, at_rest) = done(&state);
    assert!((decibels + 6.0206).abs() < 1e-3, "{decibels}");
    assert_eq!(at_rest, Some(AtRest::BothWays));
    let near = "\n.nodeset v(n1)=2.5e0\n.nodeset v(n2)=5e0\n";
    assert!(circuits[0].ends_with(" uic\n.end\n") && !circuits[0].contains(".nodeset"), "{}", circuits[0]);
    assert!(circuits[1].ends_with(&format!("{near}.op\n.end\n")), "{}", circuits[1]);
    assert!(circuits[2].ends_with(&format!(".ac dec 1 1e0 1e1{near}.end\n")), "{}", circuits[2]);

    let elsewhere = FOR.into_iter().flat_map(|time| [(time, settled(2.5)), (NEARBY, at(0.0))]).collect();
    let error = failed(simulate(gain(), elsewhere).0);
    assert_eq!(error.code, ErrorCode::NoSolution);
    assert!(error.message.contains("does not stay in the state at rest"), "{error}");

    let (state, circuits) =
        simulate(gain(), vec![(FOR[0], stuck()), (LESS_EXACT, stuck()), (CALCULATED, calculated())]);
    assert_eq!(done(&state).1, Some(AtRest::Unconfirmed));
    assert!(circuits[2].ends_with(".ac dec 1 1e0 1e1\n.end\n"));

    // Still on its way after the longest time, it begins with the voltages that it has come to.
    let on_its_way = FOR.into_iter().map(|time| (time, changing())).chain([(CALCULATED, calculated())]).collect();
    let (state, circuits) = simulate(gain(), on_its_way);
    assert_eq!(done(&state).1, Some(AtRest::Unconfirmed));
    assert!(circuits[6].ends_with(&format!(".ac dec 1 1e0 1e1{near}.end\n")), "{}", circuits[6]);
}

#[test]
fn t_simjob_15_over_time_it_does_so_only_from_the_state_at_rest() {
    let calculation = |start| Calculation::OverTime { duration: quantity(0.02), start, largest_step: None };
    let calculated = || result(switching(&[[2.5, 2.4], [5.0, 5.0]]));
    let answers = vec![(FOR[0], settled(2.5)), (NEARBY, at(2.5)), (NEARBY, calculated())];
    let state = simulate(over(calculation(Start::AtRest), Reading::Lowest), answers).0;
    assert_eq!(done(&state), (2.4, Some(AtRest::BothWays)));

    let answers = vec![(" uic\n", calculated())];
    let state = simulate(over(calculation(Start::FromZero), Reading::Lowest), answers).0;
    assert_eq!(done(&state), (2.4, None));
}

#[test]
fn t_simjob_18_less_exact_it_still_begins_at_the_state_at_rest() {
    let calculation = Calculation::OverTime { duration: quantity(0.02), start: Start::AtRest, largest_step: None };
    let setup = || over(calculation.clone(), Reading::Lowest);
    let calculated = || result(switching(&[[2.5, 2.4], [5.0, 5.0]]));
    let answers = vec![(FOR[0], settled(2.5)), (NEARBY, at(2.5)), (NEARBY, stuck()), (LESS_EXACT, calculated())];
    let (state, circuits) = simulate(setup(), answers);
    assert_eq!(done(&state), (2.4, Some(AtRest::BothWays)));
    assert_eq!(circuits[3], circuits[2].replace(ACCURACIES[0], LESS_EXACT));

    // Only the way there was less exact, and nobody has to know that.
    let answers = vec![(FOR[0], stuck()), (LESS_EXACT, settled(2.5)), (NEARBY, at(2.5)), (ACCURACIES[0], calculated())];
    let state = simulate(setup(), answers).0;
    assert_eq!(done(&state), (2.4, Some(AtRest::BothWays)));
    assert!(matches!(state, JobState::Done { less_exact: None, .. }), "{state:?}");
}

#[test]
fn t_simjob_15_a_stop_between_the_two_ways_ends_the_simulation() {
    let simulator = Arc::new(FakeSimulator::new(|circuit, stop| {
        if circuit.contains("\n.op\n") {
            return Ok(Run { result: Some(found(&[2.5, 5.0])), log: String::new() });
        }
        while !stop.is_set() {
            thread::sleep(Duration::from_millis(5));
        }
        Err(SimulatorError::Stopped)
    }));
    let bench = Bench::with(regulated(&["U1"]), simulator.clone());
    let job = bench.start(at_rest()).unwrap().job;
    while simulator.circuits().len() < 2 {
        thread::sleep(Duration::from_millis(5));
    }
    bench.jobs.stop(job).unwrap();
    assert_eq!(bench.wait(job).state, JobState::stopped(WhyStopped::Asked));
}

#[test]
fn a323_all_runs_of_a_simulation_share_its_ten_minutes() {
    let simulator = Arc::new(Slow::new(|circuit| {
        let result = if circuit.contains(" uic\n") { switching(&[[2.0, 2.5], [5.0, 5.0]]) } else { found(&[2.5, 5.0]) };
        Run { result: Some(result), log: String::new() }
    }));
    done(&Bench::with(regulated(&["U1"]), simulator.clone()).simulate(at_rest()).state);
    let given = simulator.given();
    let [by_itself, switched_on @ .., nearby] = &given[..] else { panic!("{given:?}") };
    assert_eq!(*by_itself, Duration::from_secs(600));
    // Switching on is only the second way, so it does not get all that is left.
    assert_eq!(switched_on, [Duration::from_secs(60); 6]);
    assert!(*nearby <= Duration::from_secs(600) - 7 * Slow::NEEDS, "{given:?}");
}
