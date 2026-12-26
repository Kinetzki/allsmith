use allsmith_ids::{CircuitId, JobId};
use allsmith_session::{Actor, SessionError};
use allsmith_simulation_state::{Basis, Measured};
use serde::Serialize;

/// How far a simulation has come.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SimulationReport {
    pub job: JobId,
    pub circuit: CircuitId,
    /// Who started it.
    pub actor: Actor,
    /// The one of the project that it belongs to.
    pub revision: u64,
    #[serde(flatten)]
    pub state: JobState,
    pub rests_on: Basis,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum JobState {
    Running,
    Done { measurements: Vec<Measured> },
    Stopped,
    Failed { error: SessionError },
}

impl JobState {
    pub fn is_over(&self) -> bool {
        !matches!(self, Self::Running)
    }
}
