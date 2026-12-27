use std::{
    collections::BTreeSet,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread,
    time::Duration,
};

use allsmith_electronics_model::NetName;
use allsmith_ids::{BoardId, JobId};
use allsmith_router_client::Router;
use allsmith_session::{Actor, ErrorCode, Session, SessionError};
use serde_json::json;

use crate::{
    RoutingReport,
    job::{Job, Listener},
    work::Work,
};

/// After this a job ends by itself (A141).
const LONGEST: Duration = Duration::from_secs(600);

/// The routing jobs of a project, one at a time (A145).
pub struct RoutingJobs {
    session: Arc<Session>,
    router: Arc<dyn Router>,
    listener: Listener,
    longest: Duration,
    /// Also after its end, so that its result can be read until the next one starts (A172).
    latest: Mutex<Option<Arc<Job>>>,
}

#[derive(Debug, Clone)]
pub struct RouteRequest {
    pub actor: Actor,
    /// Agents have to say which revision they read. It counts for the start only (A172).
    pub base_revision: Option<u64>,
    pub board: BoardId,
    /// All with open connections when none are chosen.
    pub nets: Option<BTreeSet<NetName>>,
}

impl RoutingJobs {
    /// The listener hears of each round and of the end, before anybody else does. It runs on the thread of the job, must
    /// return quickly, and must not ask anything here.
    pub fn new(
        session: Arc<Session>,
        router: Arc<dyn Router>,
        listener: impl Fn(&RoutingReport) + Send + Sync + 'static,
    ) -> Self {
        Self { session, router, listener: Arc::new(listener), longest: LONGEST, latest: Mutex::default() }
    }

    #[cfg(test)]
    pub(crate) fn ending_after(mut self, longest: Duration) -> Self {
        self.longest = longest;
        self
    }

    /// Returns as soon as the router has something to do.
    pub fn start(&self, request: RouteRequest) -> Result<RoutingReport, SessionError> {
        let RouteRequest { actor, base_revision, board, nets } = request;
        let reservation = self.session.reserve(actor, base_revision, board).map_err(|error| self.naming_job(error))?;
        let work = Work::new(reservation, nets)?;
        let job = Arc::new(Job::new(work.first_report(actor), Arc::clone(&self.listener)));
        let report = job.report().clone();
        // Before the thread is there, because this job can be over before the lock is free.
        *self.latest() = Some(Arc::clone(&job));
        let (router, longest) = (Arc::clone(&self.router), self.longest);
        let run = move || job.run(work, &*router, longest);
        thread::Builder::new().name("routing".to_owned()).spawn(run).map_err(|error| {
            tracing::error!(%error, "no thread for the routing job");
            *self.latest() = None;
            SessionError::new(ErrorCode::Internal, "the system has no resources left for the router")
        })?;
        Ok(report)
    }

    /// Until the job is over, but no longer than this.
    pub fn wait(&self, job: JobId, longest: Duration) -> Result<RoutingReport, SessionError> {
        Ok(self.find(job)?.wait(longest))
    }

    /// What the last finished round has brought is kept (A141). The job is over as soon as that is on the board.
    pub fn stop(&self, job: JobId) -> Result<(), SessionError> {
        self.find(job)?.stop();
        Ok(())
    }

    /// How the latest job stands.
    pub fn report(&self) -> Option<RoutingReport> {
        self.latest().as_ref().map(|job| job.report().clone())
    }

    /// When agents are locked out (A173).
    pub fn stop_for_agents(&self) {
        if let Some(job) = self.latest().as_ref().filter(|job| job.report().actor == Actor::Agent) {
            job.stop();
        }
    }

    /// Stops the job, if there is one, and waits until its result is on the board.
    pub fn finish(&self) {
        self.end(Job::stop);
    }

    /// Ends the job, if there is one, without a change of the board.
    pub fn give_up(&self) {
        self.end(Job::give_up);
    }

    fn end(&self, how: fn(&Job)) {
        let job = self.latest().clone();
        if let Some(job) = job {
            how(&job);
            job.wait(Duration::MAX);
        }
    }

    /// Whoever finds the router busy can wait for that job.
    fn naming_job(&self, error: SessionError) -> SessionError {
        match self.report().filter(|_| error.code == ErrorCode::RouterBusy) {
            Some(running) => error.with_details(json!({ "job": running.job })),
            None => error,
        }
    }

    fn find(&self, job: JobId) -> Result<Arc<Job>, SessionError> {
        let latest = self.latest().clone().filter(|latest| latest.report().job == job);
        latest.ok_or_else(|| SessionError::new(ErrorCode::NotFound, format!("there is no routing job {job} any more")))
    }

    fn latest(&self) -> MutexGuard<'_, Option<Arc<Job>>> {
        self.latest.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Whoever wants to keep the result calls `finish` first.
impl Drop for RoutingJobs {
    fn drop(&mut self) {
        self.give_up();
    }
}
