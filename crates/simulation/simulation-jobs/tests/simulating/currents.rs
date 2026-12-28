//! How exact the real simulator is over time with very small and with very large currents (A459, A460).

use std::sync::Arc;

use allsmith_electronics_model::{
    Behavior, Calculation, Channel, DataSheet, Measurand, Measurement, Place, Reading, Signal, SimulationModel, Source,
    Start, Supplied, TestSetup,
    testing::simulating::{model_from_file, models_from_values},
};
use allsmith_ids::SimulationModelId;
use allsmith_simulation_jobs::{CurvesRequest, JobState, Shown};
use allsmith_simulation_state::Outcome;
use allsmith_simulator_client::SimulatorProgram;

use crate::bench::{Bench, Part, at_rest, circuit, quantity, supply};

fn pulse([low, high]: [f64; 2], delay: f64, edge: f64, width: Option<f64>) -> Signal {
    let [low, high, delay, edge] = [low, high, delay, edge].map(quantity);
    let width = width.map(quantity);
    Signal::Pulses { low, high, delay, rise: Some(edge), fall: Some(edge), width, period: None }
}

fn source(name: &str, [plus, minus]: [&str; 2], gives: Supplied) -> Source {
    Source { gives, ..supply(name, plus, Some(minus), 0.0) }
}

fn over_time(duration: f64, start: Start) -> Calculation {
    Calculation::OverTime { duration: quantity(duration), start, largest_step: None }
}

fn voltage(across: [&str; 2], time: f64) -> Measurement {
    let [plus, minus] = across.map(|net| Place::Net(net.into()));
    Measurement {
        name: format!("after {time} s"),
        of: Measurand::Voltage { plus, minus: Some(minus) },
        value: Reading::AtTime { time: quantity(time) },
        ..at_rest().measurements.remove(0)
    }
}

fn current(into: &str, value: Reading) -> Measurement {
    let name = format!("{value:?} {into}");
    Measurement { name, of: Measurand::Current(into.into()), value, ..at_rest().measurements.remove(0) }
}

/// The measured values, and how many moments the simulator has calculated for them.
#[track_caller]
fn simulated(models: Vec<SimulationModel>, parts: &[Part], setup: TestSetup) -> (Vec<f64>, usize) {
    let bench = Bench::with(circuit(models, parts), Arc::new(SimulatorProgram::beside_current_exe().unwrap()));
    let end = bench.simulate(setup);
    let JobState::Done { measurements, less_exact: None, .. } = &end.state else { panic!("{:?}", end.state) };
    let values = measurements.iter().map(|measured| match measured.outcome {
        Outcome::Value(value) => value,
        _ => panic!("{measured:?}"),
    });
    let shown = bench.jobs.curves(end.job, &CurvesRequest { points: usize::MAX, ..CurvesRequest::default() }).unwrap();
    let Shown::Points(moments) = &shown.curves[0].shown else { panic!("{shown:?}") };
    (values.collect(), moments.len())
}

#[track_caller]
fn assert_within_1_percent(volts: f64, expected: f64) {
    assert!((volts / expected - 1.0).abs() < 0.01, "{volts} V instead of {expected} V");
}

/// What a voltage is 10 ms after 1 nA has begun to flow into `IN`.
#[track_caller]
fn from_1_na(parts: &[Part], supplies: &[(&str, f64)], across: [&str; 2]) -> f64 {
    let current = Supplied::Current(pulse([0.0, 1e-9], 1e-3, 1e-6, None));
    let supplies = supplies.iter().map(|(net, volts)| supply(net, net, None, *volts));
    let setup = TestSetup {
        calculation: over_time(20e-3, Start::AtRest),
        sources: supplies.chain([source("current", ["IN", "GND"], current)]).collect(),
        measurements: vec![voltage(across, 11e-3)],
        ..at_rest()
    };
    simulated(models_from_values(), parts, setup).0[0]
}

#[test]
fn t_deck_25_1_na_charges_a_small_capacitor() {
    let volts = from_1_na(&[("R1", "1G", &["IN", "GND"]), ("C1", "10p", &["IN", "GND"])], &[], ["IN", "GND"]);
    assert_within_1_percent(volts, 1.0 - (-1.0f64).exp());
}

#[test]
fn t_deck_25_1_na_of_a_photodiode_is_amplified() {
    let parts: [Part; 4] = [
        ("U1", "op amp", &["OUT", "IN", "GND", "VEE", "", "", "", "VCC"]),
        ("R1", "100M", &["IN", "OUT"]),
        ("C1", "100p", &["IN", "OUT"]),
        ("C2", "10p", &["IN", "GND"]),
    ];
    let volts = from_1_na(&parts, &[("VCC", 5.0), ("VEE", -5.0)], ["GND", "OUT"]);
    assert_within_1_percent(volts, 0.1 * (1.0 - (-1.0f64).exp()));
}

#[test]
fn t_deck_25_1_na_is_mirrored_by_two_transistors() {
    let parts: [Part; 3] = [
        ("Q1", "bipolar transistor", &["IN", "IN", "GND"]),
        ("Q2", "bipolar transistor", &["IN", "OUT", "GND"]),
        ("R1", "4G7", &["VCC", "OUT"]),
    ];
    // Each of the two bases takes a 278th.
    assert_within_1_percent(from_1_na(&parts, &[("VCC", 5.0)], ["VCC", "OUT"]), 4.7 / (1.0 + 2.0 / 278.0));
}

/// Puts 10 V from a supply of its own at a gate, or 0 V. What flows through its last two sources is nothing but
/// rounding, and beside 50 A that does not settle to 1 pA (F72).
const DRIVER: [&str; 9] = [
    ".subckt driver GND IN OUT",
    "V1 top GND 10",
    "B1 up top V={-5*(1+tanh(10*(V(IN,GND)-1.5)))}",
    "M1 OUT up top top SOURCE",
    "B2 down GND V={2.5*(1-tanh(10*(V(IN,GND)-1.5)))}",
    "M2 OUT down GND GND SINK",
    ".model SOURCE PMOS(vto=-1 kp=0.02)",
    ".model SINK NMOS(vto=1 kp=0.15)",
    ".ends driver",
];

const OHMS: f64 = 1e-3;

/// Two switches that take turns: the lower one is on until 0.5 µs, the upper one from 1 µs to 2 µs. From 0.2 µs on,
/// the load sends a current into the net between them.
#[track_caller]
fn half_bridge(
    amperes: f64,
    supply: Source,
    capacitor: Option<&str>,
    start: Start,
    measurements: Vec<Measurement>,
) -> (Vec<f64>, usize) {
    let values = DataSheet::Mosfet {
        channel: Channel::N,
        threshold_voltage: quantity(2.0),
        on_resistance: quantity(OHMS),
        gate_voltage: quantity(10.0),
        input_capacitance: Some(quantity(10e-9)),
        gate_drain_charge: Some(quantity(20e-9)),
        drain_voltage: Some(quantity(20.0)),
    };
    let behavior = Behavior::DataSheet(values);
    let mosfet = SimulationModel { id: SimulationModelId::new(), name: "mosfet".into(), behavior };
    let models = vec![mosfet, model_from_file("driver", &["GND", "IN", "OUT"], &DRIVER)];
    let mut parts: Vec<Part> = vec![
        ("Q1", "mosfet", &["UPPER", "SUPPLY", "PHASE"]),
        ("Q2", "mosfet", &["LOWER", "PHASE", "GND"]),
        ("U1", "driver", &["PHASE", "UPPER", "UPPER_ON"]),
        ("U2", "driver", &["GND", "LOWER", "LOWER_ON"]),
    ];
    parts.extend(capacitor.map(|farads| -> Part { ("C1", farads, &["SUPPLY", "GND"]) }));
    let upper = Supplied::Voltage(pulse([0.0, 3.3], 1e-6, 5e-9, Some(1e-6)));
    let lower = Supplied::Voltage(pulse([3.3, 0.0], 0.5e-6, 5e-9, Some(2e-6)));
    let load = Supplied::Current(pulse([0.0, amperes], 0.2e-6, 50e-9, None));
    let setup = TestSetup {
        calculation: over_time(3e-6, start),
        sources: vec![
            supply,
            source("upper", ["UPPER_ON", "PHASE"], upper),
            source("lower", ["LOWER_ON", "GND"], lower),
            source("load", ["GND", "PHASE"], load),
        ],
        measurements,
        ..at_rest()
    };
    simulated(models, &parts, setup)
}

/// Without A459, the simulator crawls here. To get the one with it, delete `.deps/simulator` and run
/// `scripts/fetch-simulator.ps1`.
#[test]
fn t_simjob_19_a_half_bridge_with_50_a_comes_to_its_end_at_the_first_try() {
    for amperes in [-50.0, 50.0] {
        // Across the switch that is on, first the lower one, then the upper one.
        let across = vec![voltage(["GND", "PHASE"], 0.4e-6), voltage(["SUPPLY", "PHASE"], 1.9e-6)];
        // From the state at rest, a circuit as small as this one comes to its end without A459, too.
        let (dropped, moments) =
            half_bridge(amperes, supply("supply", "SUPPLY", None, 28.0), None, Start::FromZero, across);
        dropped.into_iter().for_each(|dropped| assert_within_1_percent(dropped, OHMS * amperes));
        // 1000 are asked for. A simulator that crawls takes several thousand.
        assert!(moments < 3000, "{moments} moments with {amperes} A");
    }
}

/// Without A460, the simulator gives up in the first run, and only a less exact try comes to its end. In the second run,
/// ngspice as its makers have it shows currents from -32 A to 48 A (F73).
#[test]
fn t_simjob_20_beside_a_large_capacitor_no_measured_current_is_made_up() {
    for (start, capacitor) in [(Start::AtRest, "47000u"), (Start::FromZero, "10000u")] {
        let battery = Source { inner_resistance: Some(quantity(10e-3)), ..supply("battery", "SUPPLY", None, 28.0) };
        let extremes = |drain| [Reading::Lowest, Reading::Highest].map(|value| current(drain, value));
        let measured = ["Q1.2", "Q2.2"].into_iter().flat_map(extremes).collect();
        let (currents, _) = half_bridge(1.0, battery, Some(capacitor), start, measured);
        // Beside the 1 A of the load, a switch only carries what the drivers let flow into the other one, which is less.
        assert!(currents.iter().all(|current| current.abs() < 2.0), "{currents:?} A {start:?}");
    }
}
