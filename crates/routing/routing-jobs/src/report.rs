use allsmith_ids::{BoardId, JobId};
use allsmith_session::{Actor, SessionError};
use serde::Serialize;
use ts_rs::TS;

/// How far a job has come.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct RoutingReport {
    pub job: JobId,
    pub board: BoardId,
    /// Who started it.
    pub actor: Actor,
    #[serde(flatten)]
    pub state: JobState,
    /// The finished ones.
    pub rounds: u32,
    /// How many connections of the nets to route are open. The router counts them until its result is on the board.
    pub open_connections: usize,
    /// References of the components without a place. The router does not know them.
    pub unplaced: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "state", rename_all = "snake_case")]
#[ts(export)]
pub enum JobState {
    Running,
    /// The router is done, and its result is on the way to the board.
    Applying,
    Done {
        #[ts(type = "number")]
        revision: u64,
        tracks: usize,
        vias: usize,
        /// Pieces that would have broken a rule (A142).
        left_out: usize,
        /// Why the router stopped early. What it had done by then is on the board.
        failure: Option<SessionError>,
    },
    /// Stopped before the first round was over, or given up.
    Unchanged,
    /// Nothing was changed.
    Failed {
        error: SessionError,
    },
}

impl JobState {
    pub fn is_over(&self) -> bool {
        !matches!(self, Self::Running | Self::Applying)
    }
}
