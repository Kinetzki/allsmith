//! Puts models into circuits and measures them there.

use std::{fmt::Write as _, time::Duration};

use allsmith_curve_reader::read;
use allsmith_electronics_model::{DataSheet, NetName};
use allsmith_model_maker::lines;
use allsmith_model_reader::with_own_names;
use allsmith_simulation_state::{Axis, Curves, Names, Values};
use allsmith_simulator_client::{Simulator, SimulatorProgram, Stop};

/// How far a model may be from its data sheet (A318).
const TOLERANCE: f64 = 0.05;

/// Simulates over frequency at these many points from one power of ten to the next.
const POINTS: f64 = 10.0;

/// Measurements that all go into one circuit.
#[derive(Default)]
pub struct Bench {
    text: String,
    expected: Vec<Expected>,
}

struct Expected {
    circuit: String,
    volts: f64,
    /// A power of ten.
    frequency: f64,
}

impl Bench {
    /// `circuit` calls the model `part`, and `n@` is the net with these volts. In each name, `@` becomes a number that
    /// nothing else in the bench has.
    pub fn expect(&mut self, volts: f64, values: &DataSheet, circuit: &str) {
        self.expect_at(0.0, volts, values, circuit);
    }

    pub fn expect_at(&mut self, frequency: f64, volts: f64, values: &DataSheet, circuit: &str) {
        let number = (self.expected.len() + 1).to_string();
        let circuit = circuit.replace('@', &number);
        self.text += &with_part(&circuit, values, &format!("_{number}"));
        self.expected.push(Expected { circuit, volts, frequency });
    }

    #[track_caller]
    pub fn measure_at_rest(&self) {
        let curves = simulated(&format!("{}.op", self.text), self.expected.len());
        self.compare(|index, _| match &curves.nets[&net(index)] {
            Values::Real(volts) => volts[0],
            Values::Complex(_) => panic!("there is no angle at rest"),
        });
    }

    #[track_caller]
    pub fn measure_over_frequency(&self) {
        let curves = simulated(&format!("{}.ac dec {POINTS} 1 1e9", self.text), self.expected.len());
        let Axis::Frequency(frequencies) = &curves.axis else { panic!("{:?}", curves.axis) };
        self.compare(|index, frequency| {
            let point = (POINTS * frequency.log10()).round() as usize;
            assert!((frequencies[point] / frequency - 1.0).abs() < 1e-6, "{} Hz", frequencies[point]);
            match &curves.nets[&net(index)] {
                Values::Complex(volts) => f64::hypot(volts[point][0], volts[point][1]),
                Values::Real(_) => panic!("there has to be an angle"),
            }
        });
    }

    #[track_caller]
    fn compare(&self, found: impl Fn(usize, f64) -> f64) {
        let report = |(index, expected): (usize, &Expected)| {
            let Expected { circuit, volts, frequency } = expected;
            let found = found(index, *frequency);
            let is_met = (found - volts).abs() <= TOLERANCE * volts.abs();
            (!is_met).then(|| format!("{found} instead of {volts} V at {frequency} Hz in\n{circuit}\n"))
        };
        let missed: String = self.expected.iter().enumerate().filter_map(report).collect();
        assert!(missed.is_empty(), "{missed}");
    }
}

/// The voltages of the nets `n1`, `n2` and so on over time, behind the times themselves.
pub fn over_time(values: &DataSheet, circuit: &str, nets: usize, transient: &str) -> (Vec<f64>, Vec<Vec<f64>>) {
    let text = with_part(circuit, values, "_1");
    let curves = simulated(&format!("{text}.options method=gear trtol=1\n.tran {transient}"), nets);
    let Axis::Time(times) = curves.axis else { panic!("{:?}", curves.axis) };
    let volts = (0..nets).map(|index| match &curves.nets[&net(index)] {
        Values::Real(volts) => volts.clone(),
        Values::Complex(_) => panic!("there is no angle over time"),
    });
    (times, volts.collect())
}

fn with_part(circuit: &str, values: &DataSheet, mark: &str) -> String {
    let lines = with_own_names(&lines(values), mark);
    let entry = lines[0].split(' ').nth(1).unwrap();
    format!("{}\n{}\n", circuit.replace("part", entry), lines.join("\n"))
}

#[track_caller]
fn simulated(text: &str, nets: usize) -> Curves {
    let mut text = format!("* allsmith\n{text}\n");
    for number in 1..=nets {
        writeln!(text, ".save v(n{number})").unwrap();
    }
    text += ".end\n";
    let simulator = SimulatorProgram::beside_current_exe().unwrap();
    let run = simulator.run(&text, Duration::from_secs(60), &Stop::default()).unwrap();
    let result = run.result.unwrap_or_else(|| panic!("{}\n{text}", run.log));
    let names = Names { nets: (0..nets).map(net).collect(), ..Names::default() };
    read(&result, &run.log, &names).unwrap_or_else(|error| panic!("{error}\n{}\n{text}", run.log))
}

fn net(index: usize) -> NetName {
    NetName::new(&format!("n{}", index + 1))
}
