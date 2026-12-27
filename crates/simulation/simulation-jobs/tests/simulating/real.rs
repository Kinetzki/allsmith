//! With the real simulator, as the build put it beside this program.

use std::sync::Arc;

use allsmith_electronics_model::{
    Behavior, Calculation, ComponentSimulation, DataSheet, Measurand, Place, Reading, SimulationModel, matching_pins,
    testing::{
        Sample,
        simulating::{diode, model_from_file, regulator},
        two_pins,
    },
};
use allsmith_ids::SimulationModelId;
use allsmith_session::ErrorCode;
use allsmith_simulation_jobs::{CurvesRequest, JobState, Recorded, Shown};
use allsmith_simulation_state::{Measured, Outcome, Unit};
use allsmith_simulator_client::SimulatorProgram;

use crate::bench::{Bench, at_rest, quantity, supply, switched_on};

fn bench() -> Bench {
    Bench::new(Arc::new(SimulatorProgram::beside_current_exe().unwrap()))
}

fn output(state: &JobState, expected: Unit) -> f64 {
    let JobState::Done { measurements, .. } = state else { panic!("{state:?}") };
    let Measured { outcome: Outcome::Value(value), unit, .. } = measurements[0] else { panic!("{state:?}") };
    assert_eq!(unit, expected);
    value
}

#[test]
fn t_seam_62_the_real_simulator_finds_the_voltage_of_the_rc_circuit() {
    let end = bench().simulate(switched_on());
    let expected = 5.0 * (1.0 - (-1.0f64).exp());
    let volts = output(&end.state, Unit::Volts);
    assert!((volts / expected - 1.0).abs() < 1e-3, "{volts}");
}

#[test]
fn t_meter_01_the_moment_of_switching_on_has_a_value() {
    let mut setup = switched_on();
    setup.measurements[0].value = Reading::AtTime { time: quantity(0.0) };
    let volts = output(&bench().simulate(setup).state, Unit::Volts);
    assert!((0.0..1e-3).contains(&volts), "{volts}");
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

/// 5 V over a resistor that lets just that current through.
#[test]
fn t_seam_61_a_component_has_the_voltage_that_its_data_sheet_names() {
    let mut sample = Sample::new();
    sample.symbols.push(Arc::new(diode()));
    let mut sample = sample
        .with("D", &["D1"])
        .with("R", &["R1"])
        .connect("VIN", &[("R1", "1")])
        .connect("OUT", &[("R1", "2"), ("D1", "2")])
        .connect("GND", &[("D1", "1")]);
    let values = DataSheet::Led { forward_voltage: quantity(2.0), forward_current: quantity(0.02) };
    let behavior = Behavior::DataSheet(values);
    let model = SimulationModel { id: SimulationModelId::new(), name: "LED".into(), behavior };
    let copies = matching_pins(&model, &diode()).unwrap();
    let [led, resistor] = &mut sample.circuit.components[..] else { panic!("two components") };
    Arc::make_mut(led).simulation = Some(ComponentSimulation::Model { model: model.id, copies });
    Arc::make_mut(resistor).value = "150".into();
    sample.simulation_models.push(Arc::new(model));
    let simulator = Arc::new(SimulatorProgram::beside_current_exe().unwrap());
    let volts = output(&Bench::with(sample, simulator).simulate(at_rest()).state, Unit::Volts);
    assert!((volts - 2.0).abs() < 0.01, "{volts}");
}

/// The coil and the capacitor swing at 15.5 kHz, so a little more or less at the end changes a lot.
#[test]
fn t_deck_20_over_frequency_everything_comes_from_the_range_that_was_asked_for() {
    let mut sample = Sample::new();
    sample.symbols.push(Arc::new(two_pins("L", "L")));
    let mut sample = sample
        .with("R", &["R1"])
        .with("L", &["L1"])
        .with("C", &["C1"])
        .connect("VIN", &[("R1", "1")])
        .connect("COIL", &[("R1", "2"), ("L1", "1")])
        .connect("OUT", &[("L1", "2"), ("C1", "1")])
        .connect("GND", &[("C1", "2")]);
    let (ohms, henries, farads) = (10.0, 10e-3, 10.54e-9);
    for (component, value) in sample.circuit.components.iter_mut().zip(["10", "10m", "10.54n"]) {
        Arc::make_mut(component).value = value.into();
    }
    let bench = Bench::with(sample, Arc::new(SimulatorProgram::beside_current_exe().unwrap()));
    for (from, to) in [(100.0, 15e3), (10e3, 15e3), (14.9e3, 15e3)] {
        let mut setup = at_rest();
        setup.calculation = Calculation::OverFrequency {
            from: quantity(from),
            to: quantity(to),
            points_per_decade: 10,
            input: "supply".into(),
        };
        setup.measurements[0].value = Reading::HighestGain;
        let end = bench.simulate(setup);
        let turns = std::f64::consts::TAU * to;
        let at_the_end = -20.0 * (1.0 - turns * turns * henries * farads).hypot(turns * ohms * farads).log10();
        let highest = output(&end.state, Unit::Decibels);
        assert!((highest - at_the_end).abs() < 1e-3, "from {from}: {highest} dB instead of {at_the_end} dB");

        let of = vec![Recorded::Net("OUT".into())];
        let request = CurvesRequest { of, points: 1000, ..CurvesRequest::default() };
        let shown = bench.jobs.curves(end.job, &request).unwrap();
        let Shown::Points(points) = &shown.curves[0].shown else { panic!("{shown:?}") };
        let places: Vec<f64> = points.iter().map(|[place, _]| *place).collect();
        assert_eq!(places[0], from);
        assert!((places[places.len() - 1] / to - 1.0).abs() < 1e-12, "{places:?}");
        assert!(places.windows(2).all(|step| step[1] / step[0] < 10f64.powf(0.1) + 1e-9), "{places:?}");
    }
}

/// Two regulators with 1 kΩ at each output, whose files have come from different people.
fn regulated(files: [&[&str]; 2]) -> Sample {
    let mut sample = Sample::new();
    sample.symbols.push(Arc::new(regulator()));
    let mut sample = sample
        .with("AMS1117-3.3", &["U1", "U2"])
        .with("R", &["R1", "R2"])
        .connect("GND", &[("U1", "1"), ("U2", "1"), ("R1", "2"), ("R2", "2")])
        .connect("VIN", &[("U1", "3"), ("U2", "3")])
        .connect("FIRST", &[("U1", "2"), ("R1", "1")])
        .connect("SECOND", &[("U2", "2"), ("R2", "1")]);
    for (component, file) in sample.circuit.components.iter_mut().zip(files) {
        let model = model_from_file("REG", &["GND", "IN", "OUT"], file);
        let copies = matching_pins(&model, &regulator()).unwrap();
        Arc::make_mut(component).simulation = Some(ComponentSimulation::Model { model: model.id, copies });
        sample.simulation_models.push(Arc::new(model));
    }
    for component in &mut sample.circuit.components[2..] {
        Arc::make_mut(component).value = "1k".into();
    }
    sample
}

/// Before the simulation, nobody knows that they fall.
#[test]
fn t_seam_62_a_table_whose_points_fall_names_its_model() {
    let table = "e1 OUT GND VALUE={pwl(V(IN,GND),-1e30,0,low,0,high,4,1e30,4)}";
    let first = [".subckt REG GND IN OUT", "e1 OUT GND IN GND 1", ".ends REG"];
    let second = [".subckt REG GND IN OUT low=0 high=10", table, ".ends REG"];
    let simulated = |low: f64| {
        let mut sample = regulated([&first, &second]);
        let model = Arc::make_mut(&mut sample.simulation_models[1]);
        model.name = "Limiter".into();
        let Behavior::File(text) = &mut model.behavior else { panic!("{model:?}") };
        text.values.insert("low".into(), quantity(low));
        let mut setup = at_rest();
        setup.measurements[0].of = Measurand::Voltage { plus: Place::Net("SECOND".into()), minus: None };
        Bench::with(sample, Arc::new(SimulatorProgram::beside_current_exe().unwrap())).simulate(setup).state
    };
    assert!((output(&simulated(0.0), Unit::Volts) - 2.0).abs() < 1e-6);
    let JobState::Failed { error } = simulated(20.0) else { panic!("the table rises") };
    let reason = "the points of a table in it do not rise with the values that it was given";
    assert_eq!(error.to_string(), format!("the simulation model Limiter cannot be used: {reason}"));
    assert_eq!((error.code, &error.details["model"]), (ErrorCode::ModelRefused, &"Limiter".into()));
    assert!(error.details["statement"].as_str().unwrap().contains("pwl("), "{}", error.details);
}

#[test]
fn t_deck_18_parts_of_the_same_name_in_two_files_do_not_get_mixed_up() {
    let mut setup = at_rest();
    let output = setup.measurements.remove(0);
    for net in ["FIRST", "SECOND"] {
        let of = Measurand::Voltage { plus: Place::Net(net.into()), minus: None };
        setup.measurements.push(allsmith_electronics_model::Measurement { name: net.into(), of, ..output.clone() });
    }
    let inside = ["V1 p c {volts}", "R1 c q {ohms}", ".ends CORE"];
    let first = [".subckt REG GND IN OUT", "X1 OUT GND CORE volts=10", ".ends REG", ".subckt CORE p q volts=1 ohms=1k"];
    for (what, call, core) in [
        ("values in another order", "X1 OUT GND CORE", ".subckt CORE p q ohms=1k volts=4"),
        ("pins in another order", "X1 GND OUT CORE volts=4", ".subckt CORE q p volts=1 ohms=1k"),
        ("other pins", "X1 IN OUT GND CORE volts=4", ".subckt CORE in p q volts=1 ohms=1k"),
        ("no values", "X1 OUT GND CORE", ".subckt CORE p q"),
    ] {
        let second = [".subckt REG GND IN OUT", call, ".ends REG", core];
        let mut files = [first, second].map(|file| [&file[..], &inside].concat());
        if what == "no values" {
            files[1].truncate(4);
            files[1].extend(["V1 p c 4", "R1 c q 1k", ".ends CORE"]);
        }
        let simulator = Arc::new(SimulatorProgram::beside_current_exe().unwrap());
        let end = Bench::with(regulated([&files[0], &files[1]]), simulator).simulate(setup.clone());
        let JobState::Done { measurements, .. } = &end.state else { panic!("{what}: {:?}", end.state) };
        let volts: Vec<_> = measurements.iter().map(|measured| measured.outcome).collect();
        assert_eq!(volts, [Outcome::Value(5.0), Outcome::Value(2.0)], "{what}");
    }
}
