use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{
        Arc, Condvar, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use allsmith_router_client::{Router, Stop};
use allsmith_session::{ErrorCode, SessionError};

use crate::{
    JobState, RoutingReport,
    work::{Finished, Work},
};

pub type Listener = Arc<dyn Fn(&RoutingReport) + Send + Sync>;

/// Each round goes on from the last one (A141).
const ROUND: Duration = Duration::from_secs(20);

/// After so many rounds in a row that brought nothing, the next ones will not either (A141).
const MOST_IN_VAIN: u32 = 3;

pub struct Job {
    stop: Stop,
    is_given_up: AtomicBool,
    report: Mutex<RoutingReport>,
    changed: Condvar,
    listener: Listener,
}

/// What the rounds have brought, and why there was not one more if the router failed.
struct Rounds {
    last: Option<Finished>,
    failure: Option<SessionError>,
}

impl Job {
    pub fn new(report: RoutingReport, listener: Listener) -> Self {
        let (stop, is_given_up) = (Stop::default(), AtomicBool::new(false));
        Self { stop, is_given_up, report: Mutex::new(report), changed: Condvar::new(), listener }
    }

    pub fn report(&self) -> MutexGuard<'_, RoutingReport> {
        self.report.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn stop(&self) {
        self.stop.set();
    }

    pub fn give_up(&self) {
        self.is_given_up.store(true, Ordering::SeqCst);
        self.stop();
    }

    pub fn wait(&self, longest: Duration) -> RoutingReport {
        let is_busy = |report: &mut RoutingReport| !report.state.is_over();
        let waited = self.changed.wait_timeout_while(self.report(), longest, is_busy);
        waited.unwrap_or_else(PoisonError::into_inner).0.clone()
    }

    /// On a thread of its own. The board is free again before anyone hears of the end.
    pub fn run(&self, work: Work, router: &dyn Router, longest: Duration) {
        // Whoever waits for the end would wait forever otherwise.
        let result = catch_unwind(AssertUnwindSafe(|| self.lead(work, router, longest)));
        let (state, open) = result.unwrap_or_else(|_| {
            tracing::error!("the routing job ended with a panic");
            let error = SessionError::new(ErrorCode::Internal, "the router's work ended unexpectedly");
            (JobState::Failed { error }, None)
        });
        self.tell(|report| {
            report.state = state;
            report.open_connections = open.unwrap_or(report.open_connections);
        });
    }

    /// The listener hears of it before anybody who waits.
    fn tell(&self, change: impl FnOnce(&mut RoutingReport)) {
        let mut report = self.report();
        change(&mut report);
        (self.listener)(&report);
        self.changed.notify_all();
    }

    /// The state in which the job ends, and what is open by our own count.
    fn lead(&self, work: Work, router: &dyn Router, longest: Duration) -> (JobState, Option<usize>) {
        let Rounds { last, failure } = self.rounds(&work, router, longest);
        let last = last.filter(|_| !self.is_given_up.load(Ordering::SeqCst));
        match (last, failure) {
            (Some(last), failure) => {
                self.tell(|report| report.state = JobState::Applying);
                match work.take_over(last, failure) {
                    Ok((state, open)) => (state, Some(open)),
                    Err(error) => (JobState::Failed { error }, None),
                }
            }
            (None, Some(error)) => (JobState::Failed { error }, None),
            (None, None) => (JobState::Unchanged, None),
        }
    }

    fn rounds(&self, work: &Work, router: &dyn Router, longest: Duration) -> Rounds {
        let start = Instant::now();
        let mut last: Option<Finished> = None;
        let (mut open, mut in_vain) = (work.open(), 0);
        while open > 0 && in_vain < MOST_IN_VAIN && start.elapsed() < longest && !self.stop.is_set() {
            let round = match work.round(router, last.as_ref(), ROUND, &self.stop) {
                Ok(Some(round)) => round,
                Ok(None) => break,
                Err(failure) => return Rounds { last, failure: Some(failure) },
            };
            in_vain = if round.open < open { 0 } else { in_vain + 1 };
            // A round that has made it worse is not kept, and the next one tries again from where this one began.
            if last.is_none() || round.open <= open {
                open = round.open;
                last = Some(round);
            }
            self.tell(|report| {
                report.rounds += 1;
                report.open_connections = open;
            });
        }
        Rounds { last, failure: None }
    }
}
