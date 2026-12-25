//! What the router says about a round.

use serde::Deserialize;

/// The part of its result file in JSON that matters here.
#[derive(Deserialize)]
pub struct Report {
    board_statistics: Statistics,
    #[serde(default)]
    phases: Phases,
}

#[derive(Deserialize)]
struct Statistics {
    connections: Connections,
}

#[derive(Deserialize)]
struct Connections {
    incomplete_count: usize,
}

/// A router that finds nothing to do has none of these.
#[derive(Default, Deserialize)]
struct Phases {
    autorouter: Option<Autorouter>,
}

#[derive(Deserialize)]
struct Autorouter {
    #[serde(default)]
    passes_completed: u32,
}

impl Report {
    /// None when the number of open connections is not where this version of the router puts it.
    pub fn read(text: &[u8]) -> Option<Self> {
        serde_json::from_slice(text).ok()
    }

    pub fn open(&self) -> usize {
        self.board_statistics.connections.incomplete_count
    }

    pub fn passes(&self) -> u32 {
        self.phases.autorouter.as_ref().map_or(0, |autorouter| autorouter.passes_completed)
    }
}
