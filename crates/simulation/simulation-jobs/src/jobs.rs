use std::{
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread,
    time::Duration,
};

use allsmith_deck_writer::{DeckError, write};
use allsmith_doc_checks::DocError;
use allsmith_electronics_model::TestSetup;
use allsmith_ids::{CircuitId, JobId};
use allsmith_session::{Actor, ErrorCode, Session, SessionError};
use allsmith_simulator_client::Simulator;
use serde_json::json;

use crate::{
    JobState, SimulationReport,
    job::{Job, Work},
};

/// After this a simulation is given up (A323).
const LONGEST: Duration = Duration::from_secs(600);
/// One is simulated, the others wait in line (A323).
const MOST_AT_ONCE: usize = 9;

/// The simulations of a project. The simulator takes them one after the other.
pub struct SimulationJobs {
    session: Arc<Session>,
    simulator: Arc<dyn Simulator>,
    /// The oldest first. They stay until the project is closed (A301).
    jobs: Mutex<Vec<Arc<Job>>>,
}

#[derive(Debug, Clone)]
pub struct SimulationRequest {
    pub actor: Actor,
    pub circuit: CircuitId,
    /// Sent along for this one simulation (D82).
    pub setup: TestSetup,
}

impl SimulationJobs {
    pub fn new(session: Arc<Session>, simulator: Arc<dyn Simulator>) -> Self {
        Self { session, simulator, jobs: Mutex::default() }
    }

    /// Returns as soon as the simulator has something to do.
    pub fn start(&self, request: SimulationRequest) -> Result<SimulationReport, SessionError> {
        let SimulationRequest { actor, circuit, setup } = request;
        let (revision, state) = {
            let view = self.session.view();
            (view.revision(), view.circuit(circuit)?)
        };
        let deck = write(&state, &setup).map_err(refused)?;
        let report = SimulationReport {
            job: JobId::new(),
            circuit,
            actor,
            revision,
            state: JobState::Running,
            rests_on: deck.basis.clone(),
        };
        let job = Arc::new(Job::new(report.clone()));
        let mut jobs = self.jobs();
        if jobs.iter().filter(|job| !job.report().state.is_over()).count() >= MOST_AT_ONCE {
            let message = format!("{MOST_AT_ONCE} simulations are running or waiting already");
            return Err(SessionError::new(ErrorCode::SimulatorBusy, message));
        }
        let (own, simulator) = (Arc::clone(&job), Arc::clone(&self.simulator));
        let work = Work { deck, measurements: setup.measurements };
        let run = move || own.run(&work, &*simulator, LONGEST);
        thread::Builder::new().name("simulation".to_owned()).spawn(run).map_err(|error| {
            tracing::error!(%error, "no thread for the simulation");
            SessionError::new(ErrorCode::Internal, "the system has no resources left for the simulator")
        })?;
        jobs.push(job);
        Ok(report)
    }

    /// Until the simulation is over, but no longer than this.
    pub fn wait(&self, job: JobId, longest: Duration) -> Result<SimulationReport, SessionError> {
        Ok(self.find(job)?.wait(longest))
    }

    pub fn stop(&self, job: JobId) -> Result<(), SessionError> {
        self.find(job)?.stop();
        Ok(())
    }

    /// When agents are locked out.
    pub fn stop_for_agents(&self) {
        let jobs = self.jobs();
        jobs.iter().filter(|job| job.report().actor == Actor::Agent).for_each(|job| job.stop());
    }

    /// Stops all simulations and waits until the simulator is gone.
    pub fn finish(&self) {
        let jobs = self.jobs().clone();
        jobs.iter().for_each(|job| job.stop());
        for job in jobs {
            job.wait(Duration::MAX);
        }
    }

    fn find(&self, job: JobId) -> Result<Arc<Job>, SessionError> {
        let found = self.jobs().iter().find(|known| known.report().job == job).cloned();
        found.ok_or_else(|| SessionError::new(ErrorCode::NotFound, format!("there is no simulation {job}")))
    }

    fn jobs(&self) -> MutexGuard<'_, Vec<Arc<Job>>> {
        self.jobs.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for SimulationJobs {
    fn drop(&mut self) {
        self.finish();
    }
}

fn refused(error: DeckError) -> SessionError {
    let message = error.to_string();
    match error {
        DeckError::SetupInvalid(DocError::InvalidArgs { field, .. }) => {
            SessionError::new(ErrorCode::SetupInvalid, message).with_details(json!({ "field": field }))
        }
        DeckError::SetupInvalid(_) => SessionError::new(ErrorCode::SetupInvalid, message),
        DeckError::NothingToSimulate => SessionError::new(ErrorCode::NothingToSimulate, message),
        DeckError::TooLarge { .. } => SessionError::new(ErrorCode::TooManySteps, message),
    }
}
