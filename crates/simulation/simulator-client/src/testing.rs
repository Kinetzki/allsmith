//! A simulator that does what a test tells it.

use std::{
    sync::{Mutex, PoisonError},
    time::Duration,
};

use crate::{Run, Simulator, SimulatorError, Stop};

type Answer = dyn Fn(&str, &Stop) -> Result<Run, SimulatorError> + Send + Sync;

pub struct FakeSimulator {
    answer: Box<Answer>,
    circuits: Mutex<Vec<String>>,
}

impl FakeSimulator {
    /// The answer is asked for in each run. It can wait for the stop, as the real simulator would.
    pub fn new(answer: impl Fn(&str, &Stop) -> Result<Run, SimulatorError> + Send + Sync + 'static) -> Self {
        Self { answer: Box::new(answer), circuits: Mutex::default() }
    }

    /// One that finds these voltages at rest, for the nets n1, n2 and so on.
    pub fn at_rest(volts: &'static [f64]) -> Self {
        Self::new(|_, _| Ok(Run { result: Some(at_rest(volts)), log: String::new() }))
    }

    /// Those that it has got so far.
    pub fn circuits(&self) -> Vec<String> {
        self.circuits.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

impl Simulator for FakeSimulator {
    fn run(&self, circuit: &str, _: Duration, stop: &Stop) -> Result<Run, SimulatorError> {
        self.circuits.lock().unwrap_or_else(PoisonError::into_inner).push(circuit.to_owned());
        (self.answer)(circuit, stop)
    }
}

/// The file that the simulator leaves for a calculation at rest.
pub fn at_rest(volts: &[f64]) -> Vec<u8> {
    let count = volts.len();
    let nets: String = (0..count).map(|index| format!("\t{index}\tv(n{})\tvoltage\n", index + 1)).collect();
    let header = format!(
        "Title: * allsmith\nPlotname: Operating Point\nFlags: real\nNo. Variables: {count}\nNo. Points: 1       \n\
         Variables:\n{nets}Binary:\n"
    );
    header.into_bytes().into_iter().chain(volts.iter().flat_map(|volts| volts.to_le_bytes())).collect()
}
