//! A simulator that does what a test tells it.

use std::{
    sync::{Mutex, PoisonError},
    thread,
    time::Duration,
};

use crate::{Run, Simulator, SimulatorError, Stop};

type Answer = dyn Fn(&str, &Stop) -> Result<Run, SimulatorError> + Send + Sync;

pub struct FakeSimulator {
    answer: Box<Answer>,
    /// By a clock that is played.
    needs: Duration,
    circuits: Mutex<Vec<String>>,
}

impl FakeSimulator {
    /// The answer is asked for in each run. It can wait for the stop, as the real simulator would.
    pub fn new(answer: impl Fn(&str, &Stop) -> Result<Run, SimulatorError> + Send + Sync + 'static) -> Self {
        Self { answer: Box::new(answer), needs: Duration::ZERO, circuits: Mutex::default() }
    }

    /// Whoever gives it less time gets no result.
    pub fn that_needs(self, needs: Duration) -> Self {
        Self { needs, ..self }
    }

    /// One that finds these voltages at rest, for the nets n1, n2 and so on.
    pub fn at_rest(volts: &'static [f64]) -> Self {
        Self::new(|_, _| Ok(Run { result: Some(at_rest(volts)), log: String::new() }))
    }

    /// One that finds a wave with this many points for each of so many nets, from 0 to 1 s.
    pub fn over_time(nets: usize, points: usize) -> Self {
        let result = over_time(nets, points);
        Self::new(move |_, _| Ok(Run { result: Some(result.clone()), log: String::new() }))
    }

    /// One that comes to no end until it is stopped.
    pub fn endless() -> Self {
        Self::new(|_, stop| {
            while !stop.is_set() {
                thread::sleep(Duration::from_millis(5));
            }
            Err(SimulatorError::Stopped)
        })
    }

    /// Those that it has got so far.
    pub fn circuits(&self) -> Vec<String> {
        self.circuits.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

impl Simulator for FakeSimulator {
    fn run(&self, circuit: &str, longest: Duration, stop: &Stop) -> Result<Run, SimulatorError> {
        self.circuits.lock().unwrap_or_else(PoisonError::into_inner).push(circuit.to_owned());
        if longest < self.needs { Err(SimulatorError::TooLate) } else { (self.answer)(circuit, stop) }
    }
}

/// The file that the simulator leaves for a calculation at rest.
pub fn at_rest(volts: &[f64]) -> Vec<u8> {
    result("Operating Point", 1, volts.len(), &[], volts.iter().copied())
}

/// The one for the end of a time in which everything was switched on. Each net has a voltage, and one that it comes to
/// at the very last.
pub fn switched_on(volts: &[[f64; 2]]) -> Vec<u8> {
    through_time(&[0.015, 0.0195, 0.02], volts, |index| usize::from(index == 2))
}

/// The same for a circuit in which each net goes up and down between two voltages.
pub fn swinging(volts: &[[f64; 2]]) -> Vec<u8> {
    let times: Vec<f64> = (0..=20).map(|index| 0.015 + f64::from(index) * 0.000_25).collect();
    through_time(&times, volts, |index| index % 2)
}

/// `which` says for each moment which of its two voltages a net has.
fn through_time(times: &[f64], volts: &[[f64; 2]], which: impl Fn(usize) -> usize) -> Vec<u8> {
    let point = |(index, time): (usize, &f64)| {
        let which = which(index);
        [*time].into_iter().chain(volts.iter().map(move |net| net[which]))
    };
    result("Transient Analysis", times.len(), volts.len(), &["time"], times.iter().enumerate().flat_map(point))
}

/// The one for a calculation at 1 and 10 Hz. Each net has the same voltage at both, without an angle.
pub fn over_frequency(volts: &[f64]) -> Vec<u8> {
    let point = |hertz: f64| [hertz].into_iter().chain(volts.iter().copied()).flat_map(|number| [number, 0.0]);
    let numbers = [1.0, 10.0].into_iter().flat_map(point);
    let real = result("AC Analysis", 2, volts.len(), &["frequency"], numbers);
    let flags = real.windows(4).position(|bytes| bytes == b"real").expect("every result says this");
    [&real[..flags], b"complex", &real[flags + 4..]].concat()
}

/// The one for a calculation over time.
fn over_time(nets: usize, points: usize) -> Vec<u8> {
    let point = |index: usize| {
        let time = index as f64 / (points - 1) as f64;
        [time].into_iter().chain((1..=nets).map(move |net| (time * net as f64 * 7.0).sin()))
    };
    result("Transient Analysis", points, nets, &["time"], (0..points).flat_map(point))
}

fn result(plot: &str, points: usize, nets: usize, axis: &[&str], numbers: impl Iterator<Item = f64>) -> Vec<u8> {
    let names = axis.iter().map(|name| (*name).to_owned()).chain((1..=nets).map(|net| format!("v(n{net})")));
    let variables: String = names.enumerate().map(|(index, name)| format!("\t{index}\t{name}\tvoltage\n")).collect();
    let header = format!(
        "Title: * allsmith\nPlotname: {plot}\nFlags: real\nNo. Variables: {}\nNo. Points: {points}       \n\
         Variables:\n{variables}Binary:\n",
        axis.len() + nets
    );
    header.into_bytes().into_iter().chain(numbers.flat_map(f64::to_le_bytes)).collect()
}
