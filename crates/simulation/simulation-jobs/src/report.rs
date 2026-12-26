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
    /// For the ones that were started before.
    Waiting,
    Running,
    Done {
        measurements: Vec<Measured>,
    },
    Stopped {
        why: WhyStopped,
    },
    Failed {
        error: SessionError,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WhyStopped {
    /// By the user, an agent, or the end of the program.
    Asked,
    /// It took longer than 10 minutes (A323).
    TookTooLong,
}

impl JobState {
    pub fn is_over(&self) -> bool {
        !matches!(self, Self::Waiting | Self::Running)
    }
}
