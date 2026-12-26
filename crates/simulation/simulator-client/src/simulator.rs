use std::time::Duration;

use allsmith_helper_process::Stop;
use thiserror::Error;

pub trait Simulator: Send + Sync {
    /// `circuit` is in the simulator's language. Returns when it is simulated, or when the simulator gave up.
    fn run(&self, circuit: &str, longest: Duration, stop: &Stop) -> Result<Run, SimulatorError>;
}

/// What the simulator left behind. Nobody has checked it yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    /// In its binary format. None when it gave up, and then the log says why.
    pub result: Option<Vec<u8>>,
    /// Without folders that would tell who the user is.
    pub log: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SimulatorError {
    #[error("the simulator cannot be started: {reason}")]
    Unavailable { reason: String },
    #[error("the simulator failed: {reason}")]
    Failed {
        reason: String,
        /// What the simulator wrote down, without folders that would tell who the user is.
        log: String,
    },
    #[error("the simulator did not end in time")]
    TooLate,
    #[error("the simulator was stopped")]
    Stopped,
}

impl SimulatorError {
    pub(crate) fn unavailable(reason: impl Into<String>) -> Self {
        Self::Unavailable { reason: reason.into() }
    }

    pub(crate) fn failed(reason: impl Into<String>) -> Self {
        Self::Failed { reason: reason.into(), log: String::new() }
    }
}
