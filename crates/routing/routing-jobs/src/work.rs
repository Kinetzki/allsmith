use std::{collections::BTreeSet, time::Duration};

use allsmith_copper_geometry::Copper;
use allsmith_electronics_model::NetName;
use allsmith_electronics_state::BoardState;
use allsmith_ids::JobId;
use allsmith_router_client::{Limits, Round, Router, RouterError, Stop, Task};
use allsmith_session::{Actor, ErrorCode, Laid, Reservation, SessionError};
use allsmith_specctra::{Routed, RouterInput, WriteError, count_open, read, write};
use serde_json::json;

use crate::{
    JobState, RoutingReport,
    unbroken::{Unbroken, without_broken},
};

/// What the router is to do, and the board that waits for it.
pub struct Work {
    reservation: Reservation,
    copper: Copper,
    input: RouterInput,
    nets: Option<BTreeSet<NetName>>,
}

/// A round whose result can be read.
pub struct Finished {
    /// As the router wrote it, for the next round.
    result: Vec<u8>,
    routed: Routed,
    /// By the router's count.
    pub open: usize,
}

impl Work {
    pub fn new(reservation: Reservation, nets: Option<BTreeSet<NetName>>) -> Result<Self, SessionError> {
        let copper = copper_of(reservation.board());
        if let Some(net) = nets.iter().flatten().find(|net| !copper.nets().any(|known| known == *net)) {
            let message = format!("nothing on this board belongs to a net `{net}`");
            return Err(SessionError::new(ErrorCode::NotFound, message));
        }
        let input = write(reservation.board(), &copper, nets.as_ref()).map_err(cannot_write)?;
        if input.open == 0 {
            let message = "there is nothing to route: no connection is open between components that have a place";
            let details = json!({ "unplaced": input.left_out });
            return Err(SessionError::new(ErrorCode::NothingToRoute, message).with_details(details));
        }
        Ok(Self { reservation, copper, input, nets })
    }

    pub fn first_report(&self, actor: Actor) -> RoutingReport {
        RoutingReport {
            job: JobId::new(),
            board: self.reservation.board().board.id,
            actor,
            state: JobState::Running,
            rounds: 0,
            open_connections: self.input.open,
            unplaced: self.input.left_out.clone(),
        }
    }

    pub fn open(&self) -> usize {
        self.input.open
    }

    /// Nothing when it was stopped.
    pub fn round(
        &self,
        router: &dyn Router,
        last: Option<&Finished>,
        time: Duration,
        stop: &Stop,
    ) -> Result<Option<Finished>, SessionError> {
        let minimum = &self.reservation.board().board.rules.minimum;
        let limits = Limits {
            narrowest_track: minimum.track_width.nm(),
            copper_to_hole: minimum.copper_to_hole.nm(),
            hole_to_hole: minimum.hole_to_hole.nm(),
        };
        let task = Task { board: &self.input.file, limits };
        match router.round(&task, last.map(|last| &*last.result), time, stop) {
            Ok(Round { result, open, .. }) => {
                let routed = read(&result, &self.input.names)
                    .map_err(|error| SessionError::new(ErrorCode::RouterBadResult, error.to_string()))?;
                Ok(Some(Finished { result, routed, open }))
            }
            Err(RouterError::Stopped) => Ok(None),
            Err(error @ RouterError::Unavailable { .. }) => {
                Err(SessionError::new(ErrorCode::RouterUnavailable, error.to_string()))
            }
            Err(error @ RouterError::Failed { .. }) => {
                Err(SessionError::new(ErrorCode::RouterFailed, error.to_string()))
            }
        }
    }

    /// Frees the board. The number is that of the connections that are still open once the copper areas are filled.
    pub fn take_over(self, last: Finished, failure: Option<SessionError>) -> Result<(JobState, usize), SessionError> {
        let Self { reservation, copper, nets, .. } = self;
        let Unbroken { tracks, vias, left_out } = without_broken(reservation.board(), &copper, last.routed);
        let counts = (tracks.len(), vias.len());
        let Laid { outcome, board } = reservation.lay("Route board", tracks, vias)?;
        let open = count_open(&board, &copper_of(&board), nets.as_ref()).map_err(cannot_write)?;
        tracing::info!(tracks = counts.0, vias = counts.1, left_out, open, "the router's result is on the board");
        let revision = outcome.revision;
        Ok((JobState::Done { revision, tracks: counts.0, vias: counts.1, left_out, failure }, open))
    }
}

fn copper_of(state: &BoardState) -> Copper {
    Copper::new(&state.board, &state.footprints).with_areas(&state.areas)
}

fn cannot_write(error: WriteError) -> SessionError {
    let WriteError::NoOutline { .. } = &error;
    SessionError::new(ErrorCode::NoOutline, error.to_string())
}
