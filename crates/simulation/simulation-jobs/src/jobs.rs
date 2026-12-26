use std::{
    sync::{Arc, Mutex, MutexGuard, PoisonError},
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
    CurvesRequest, JobState, ShownCurves, SimulationReport,
    curves::{MOST_BYTES, shown, too_many},
    job::{Job, Work},
    line::{Line, MOST_AT_ONCE, Refusal},
};

/// The simulations of a project. The simulator takes them one after the other.
pub struct SimulationJobs {
    session: Arc<Session>,
    line: Arc<Line>,
    jobs: Arc<Jobs>,
}

/// The oldest first. They stay until the project is closed, but only the newest keep their curves (A301).
#[derive(Default)]
struct Jobs(Mutex<Vec<Arc<Job>>>);

#[derive(Debug, Clone)]
pub struct SimulationRequest {
    pub actor: Actor,
    pub circuit: CircuitId,
    /// Sent along for this one simulation (D82).
    pub setup: TestSetup,
}

impl SimulationJobs {
    pub fn new(session: Arc<Session>, simulator: Arc<dyn Simulator>) -> Self {
        Self { session, line: Arc::new(Line::new(simulator)), jobs: Arc::default() }
    }

    /// Returns as soon as the simulation runs or stands in line.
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
            state: JobState::Waiting,
            rests_on: deck.basis.clone(),
        };
        let job = Arc::new(Job::new(report));
        let jobs = Arc::clone(&self.jobs);
        let work = Work { deck, keep: Box::new(move || jobs.make_room()) };
        // Held until it is listed, so that whoever stops all of them does not miss it.
        let mut all = self.jobs.all();
        self.line.join(&job, work).map_err(|refusal| match refusal {
            Refusal::Full => {
                let message = format!("{MOST_AT_ONCE} simulations are running or waiting already");
                SessionError::new(ErrorCode::SimulatorBusy, message)
            }
            Refusal::NoThread(error) => {
                tracing::error!(%error, "no thread for the simulation");
                SessionError::new(ErrorCode::Internal, "the system has no resources left for the simulator")
            }
        })?;
        all.push(Arc::clone(&job));
        drop(all);
        let report = job.report().clone();
        Ok(report)
    }

    /// Until the simulation is over, but no longer than this.
    pub fn wait(&self, job: JobId, longest: Duration) -> Result<SimulationReport, SessionError> {
        Ok(self.jobs.find(job)?.wait(longest))
    }

    /// Does nothing to one that is over.
    pub fn stop(&self, job: JobId) -> Result<(), SessionError> {
        self.line.stop(&*self.jobs.find(job)?);
        Ok(())
    }

    /// When agents are locked out.
    pub fn stop_for_agents(&self) {
        self.stop_all(|report| report.actor == Actor::Agent);
    }

    pub fn curves(&self, job: JobId, request: &CurvesRequest) -> Result<ShownCurves, SessionError> {
        let job = self.jobs.find(job)?;
        let report = job.report().clone();
        let curves = match report.state {
            JobState::Done { .. } => {
                job.curves().clone().ok_or("has lost its curves, because newer ones needed the room; simulate again")
            }
            JobState::Failed { error } => return Err(error),
            JobState::Waiting | JobState::Running => Err("has no curves yet, because it is not over"),
            JobState::Stopped { .. } => Err("has no curves, because it was stopped"),
        };
        let missing = |why| SessionError::new(ErrorCode::NotFound, format!("the simulation {why}"));
        let curves = curves.map_err(missing)?;
        shown(&curves, &report.rests_on, request)
    }

    /// Stops all simulations and waits until the simulator is gone.
    pub fn finish(&self) {
        self.stop_all(|_| true);
        self.line.finish();
    }

    fn stop_all(&self, which: impl Fn(&SimulationReport) -> bool) {
        let jobs = self.jobs.all().clone();
        // The last first, so that none of them gets its turn meanwhile.
        for job in jobs.iter().rev().filter(|job| which(&job.report())) {
            self.line.stop(job);
        }
    }
}

impl Drop for SimulationJobs {
    fn drop(&mut self) {
        self.finish();
    }
}

impl Jobs {
    fn all(&self) -> MutexGuard<'_, Vec<Arc<Job>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn find(&self, job: JobId) -> Result<Arc<Job>, SessionError> {
        let found = self.all().iter().find(|known| known.id() == job).cloned();
        found.ok_or_else(|| SessionError::new(ErrorCode::NotFound, format!("there is no simulation {job}")))
    }

    fn make_room(&self) {
        let jobs = self.all().clone();
        let with_curves: Vec<_> = jobs.iter().filter(|job| job.curves().is_some()).collect();
        let size = |job: &&Arc<Job>| job.curves().as_ref().map_or(0, |curves| curves.bytes());
        let sizes: Vec<usize> = with_curves.iter().copied().map(|job| size(&job)).collect();
        for job in &with_curves[..too_many(&sizes, MOST_BYTES)] {
            *job.curves() = None;
        }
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
