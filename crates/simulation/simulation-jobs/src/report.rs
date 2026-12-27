use std::num::NonZeroUsize;

use allsmith_ids::{CircuitId, JobId, TestSetupId};
use allsmith_session::{Actor, SessionError};
use allsmith_simulation_state::{AtRest, Basis, ChangedValue, Measured, Varied};
use serde::Serialize;
use ts_rs::TS;

/// How far a simulation has come.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "simulation/")]
pub struct SimulationReport {
    pub job: JobId,
    pub circuit: CircuitId,
    /// The saved one that it was started with. None when a test setup was sent along for this one simulation (D82).
    pub test_setup: Option<TestSetupId>,
    /// Who started it.
    pub actor: Actor,
    /// The one of the project that it belongs to.
    #[ts(type = "number")]
    pub revision: u64,
    #[serde(flatten)]
    pub state: JobState,
    /// None when the test setup has no variation.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub runs: Option<Runs>,
    pub rests_on: Basis,
}

/// Those of a simulation with a variation (D79). They count from 1.
#[derive(Debug, Clone, Default, PartialEq, Serialize, TS)]
#[ts(export, export_to = "simulation/")]
pub struct Runs {
    /// With those that have failed.
    pub done: usize,
    /// "Extremes" needs fewer than it says at first when a measurement has no value.
    pub of: usize,
    pub failed: usize,
    /// The first of those that have failed, but only when the simulation is over.
    pub failures: Vec<FailedRun>,
    #[serde(flatten)]
    pub varied: Varied,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "simulation/")]
pub struct FailedRun {
    pub run: usize,
    /// At most 10 values. With tolerances there can be more.
    pub changed: Vec<ChangedValue>,
    pub error: SessionError,
}

/// The last simulations of a saved test setup that came to a result, whoever started them (D83).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "simulation/")]
pub struct SimulationResults {
    pub latest: Option<SimulationReport>,
    /// To compare the latest with.
    pub before: Option<SimulationReport>,
    /// Whether the latest would not be the same any more if it were simulated now (A302).
    #[serde(rename = "outdated")]
    pub is_outdated: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "state", rename_all = "snake_case")]
#[ts(export, export_to = "simulation/")]
pub enum JobState {
    /// For the ones that were started before.
    Waiting,
    Running,
    Done {
        measurements: Vec<Measured>,
        /// Only when the simulator alone could be wrong about it.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        at_rest: Option<AtRest>,
        /// How many runs the simulator had to repeat with a coarser accuracy (A438).
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        less_exact: Option<NonZeroUsize>,
    },
    Stopped {
        why: WhyStopped,
        /// Of the runs that were done by then. None of their limits counts as passed.
        #[serde(skip_serializing_if = "Vec::is_empty")]
        #[ts(optional, as = "Option<Vec<Measured>>")]
        measurements: Vec<Measured>,
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        at_rest: Option<AtRest>,
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        less_exact: Option<NonZeroUsize>,
    },
    Failed {
        error: SessionError,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "simulation/")]
pub enum WhyStopped {
    /// By the user, an agent, or the end of the program.
    Asked,
    /// It took longer than 10 minutes (A323).
    TookTooLong,
}

impl JobState {
    /// Without a result.
    pub const fn stopped(why: WhyStopped) -> Self {
        Self::Stopped { why, measurements: Vec::new(), at_rest: None, less_exact: None }
    }

    pub fn is_over(&self) -> bool {
        !matches!(self, Self::Waiting | Self::Running)
    }
}
