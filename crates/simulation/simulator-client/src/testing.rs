//! A simulator that does what a test tells it.

use std::{
    sync::{Mutex, PoisonError},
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
