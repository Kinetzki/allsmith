//! Runs the simulator, one circuit at a time.
//!
//! The simulator is ngspice, a program of its own without a window. It gets a file and leaves files, and nothing of it
//! remains after a run.

mod program;
mod simulator;
#[cfg(feature = "testing")]
pub mod testing;
#[cfg(test)]
mod tests;

pub use allsmith_helper_process::Stop;
pub use program::SimulatorProgram;
pub use simulator::{Run, Simulator, SimulatorError};
