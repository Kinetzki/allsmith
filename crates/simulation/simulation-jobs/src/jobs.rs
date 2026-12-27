use std::{
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use allsmith_electronics_model::{Circuit, TestSetup};
use allsmith_ids::{CircuitId, JobId, TestSetupId};
use allsmith_session::{Actor, ErrorCode, Session, SessionError};
use allsmith_simulation_state::Basis;
use allsmith_simulator_client::Simulator;

use crate::{
    CurvesRequest, JobState, Runs, ShownCurves, SimulationReport, SimulationResults, TableRequest,
    curves::shown,
    job::{Job, Listener, Task},
    kept::{Kept, MOST_BYTES, OF_A_TEST_SETUP, surplus},
    line::{Line, MOST_AT_ONCE, Refusal},
    runs::Work,
    table::table,
};

/// The simulations of a project. The simulator takes them one after the other.
pub struct SimulationJobs {
    session: Arc<Session>,
    line: Arc<Line>,
    jobs: Arc<Jobs>,
    listener: Listener,
}

/// The oldest first. Their reports stay until the project is closed, but only the newest keep their curves (A301).
#[derive(Default)]
struct Jobs(Mutex<Vec<Arc<Job>>>);

#[derive(Debug, Clone)]
pub struct SimulationRequest {
    pub actor: Actor,
    pub circuit: CircuitId,
    pub setup: Setup,
}

#[derive(Debug, Clone)]
pub enum Setup {
    /// One of the circuit. User and agents see the same results of it (D83).
    Saved(TestSetupId),
    /// Sent along for this one simulation. Its result is only for whoever knows the job (D82).
    Sent(Box<TestSetup>),
}

impl SimulationJobs {
    /// The listener hears of every step of each simulation in their order, before anybody else does. It must return
    /// quickly, and must not ask anything here.
    pub fn new(
        session: Arc<Session>,
        simulator: Arc<dyn Simulator>,
        listener: impl Fn(&SimulationReport) + Send + Sync + 'static,
    ) -> Self {
        Self { session, line: Arc::new(Line::new(simulator)), jobs: Arc::default(), listener: Arc::new(listener) }
    }

    /// Returns as soon as the simulation runs or stands in line.
    pub fn start(&self, request: SimulationRequest) -> Result<SimulationReport, SessionError> {
        let SimulationRequest { actor, circuit, setup } = request;
        let (revision, state) = {
            let view = self.session.view();
            (view.revision(), view.circuit(circuit)?)
        };
        let (test_setup, setup) = match setup {
            Setup::Saved(id) => (Some(id), saved(&state.circuit, id)?.clone()),
            Setup::Sent(setup) => (None, *setup),
        };
        let work = Work::new(state, setup)?;
        let of = work.plan.count(&[]);
        let report = SimulationReport {
            job: JobId::new(),
            circuit,
            test_setup,
            actor,
            revision,
            state: JobState::Waiting,
            runs: work.plan.has_variation().then(|| Runs { of, ..Runs::default() }),
            rests_on: work.deck.basis.clone(),
        };
        let job = Arc::new(Job::new(report, Arc::clone(&self.listener)));
        let jobs = Arc::clone(&self.jobs);
        let task = Task { work, make_room: Box::new(move || jobs.make_room()) };
        // Held until it is listed, so that whoever stops all of them does not miss it.
        let mut all = self.jobs.all();
        self.line.join(&job, task).map_err(|refusal| match refusal {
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

    pub fn results(&self, circuit: CircuitId, test_setup: TestSetupId) -> Result<SimulationResults, SessionError> {
        let state = self.session.view().circuit(circuit)?;
        let setup = saved(&state.circuit, test_setup)?.clone();
        let mut latest = self.jobs.latest(circuit, test_setup).into_iter();
        let (report, kept) = latest.next().unzip();
        let is_outdated = kept.is_some_and(|kept| !Work::new(state, setup).is_ok_and(|now| kept.is_up_to_date(&now)));
        Ok(SimulationResults { latest: report, before: latest.next().map(|(report, _)| report), is_outdated })
    }

    pub fn curves(&self, job: JobId, request: &CurvesRequest) -> Result<ShownCurves, SessionError> {
        let (kept, rests_on) = self.kept(job)?;
        shown(&kept, &rests_on, request)
    }

    /// The same curves with all of their points, as CSV.
    pub fn table(&self, job: JobId, request: &TableRequest) -> Result<String, SessionError> {
        let (kept, rests_on) = self.kept(job)?;
        table(&kept, &rests_on, request)
    }

    fn kept(&self, job: JobId) -> Result<(Arc<Kept>, Basis), SessionError> {
        let job = self.jobs.find(job)?;
        let SimulationReport { state, rests_on, .. } = job.report().clone();
        let why = match (state, job.kept()) {
            (JobState::Done { .. } | JobState::Stopped { .. }, Some(kept)) => return Ok((kept, rests_on)),
            (JobState::Failed { error }, _) => return Err(error),
            (JobState::Waiting | JobState::Running, _) => "has no curves yet, because it is not over",
            (JobState::Stopped { measurements, .. }, None) if measurements.is_empty() => {
                "has no curves, because it was stopped"
            }
            (JobState::Done { .. } | JobState::Stopped { .. }, None) => {
                "has lost its curves, because newer ones needed the room; simulate again"
            }
        };
        Err(SessionError::new(ErrorCode::NotFound, format!("the simulation {why}")))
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

    /// Those that still have a result, the newest first.
    fn latest(&self, circuit: CircuitId, test_setup: TestSetupId) -> Vec<(SimulationReport, Arc<Kept>)> {
        let jobs = self.all();
        let of_setup = jobs.iter().rev().filter_map(|job| {
            let report = job.report();
            let is_of_setup = report.circuit == circuit && report.test_setup == Some(test_setup);
            is_of_setup.then(|| report.clone()).filter(|report| report.state.is_over()).zip(job.kept())
        });
        of_setup.take(OF_A_TEST_SETUP).collect()
    }

    fn make_room(&self) {
        let jobs = self.all();
        let results: Vec<_> = jobs.iter().filter_map(|job| Some((job, job.kept()?.bytes()))).collect();
        let sizes = results.iter().map(|(job, bytes)| {
            let report = job.report();
            (report.test_setup.map(|setup| (report.circuit, setup)), *bytes)
        });
        for place in surplus(sizes, MOST_BYTES) {
            results[place].0.forget();
        }
    }
}

fn saved(circuit: &Circuit, id: TestSetupId) -> Result<&TestSetup, SessionError> {
    let found = circuit.test_setups.iter().find(|saved| saved.id == id);
    let missing = || SessionError::new(ErrorCode::NotFound, format!("the circuit has no test setup {id}"));
    found.map(|saved| &saved.setup).ok_or_else(missing)
}
