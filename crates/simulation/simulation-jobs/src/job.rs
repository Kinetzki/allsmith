use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use allsmith_ids::JobId;
use allsmith_session::{ErrorCode, SessionError};
use allsmith_simulator_client::{Simulator, Stop};

use crate::{
    JobState, SimulationReport, WhyStopped,
    kept::Kept,
    runs::{End, Work},
};

/// Of the runs of a simulation. Many take only a few milliseconds.
const NEWS_EVERY: Duration = Duration::from_millis(200);

pub type Listener = Arc<dyn Fn(&SimulationReport) + Send + Sync>;

pub struct Job {
    id: JobId,
    stop: Stop,
    report: Mutex<SimulationReport>,
    changed: Condvar,
    listener: Listener,
    /// None until it is done, and again when newer ones need the room (A301).
    kept: Mutex<Option<Arc<Kept>>>,
}

pub struct Task {
    pub work: Work,
    /// Called when there is something to keep, before anybody hears of the end.
    pub make_room: Box<dyn FnOnce() + Send>,
}

impl Job {
    pub fn new(report: SimulationReport, listener: Listener) -> Self {
        let id = report.job;
        let (report, kept) = (Mutex::new(report), Mutex::default());
        Self { id, stop: Stop::default(), report, changed: Condvar::new(), listener, kept }
    }

    pub fn id(&self) -> JobId {
        self.id
    }

    pub fn report(&self) -> MutexGuard<'_, SimulationReport> {
        self.report.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn kept(&self) -> Option<Arc<Kept>> {
        self.place_for_what_is_kept().clone()
    }

    pub fn forget(&self) {
        *self.place_for_what_is_kept() = None;
    }

    fn place_for_what_is_kept(&self) -> MutexGuard<'_, Option<Arc<Kept>>> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn stop(&self) {
        self.stop.set();
    }

    pub fn wait(&self, longest: Duration) -> SimulationReport {
        let is_busy = |report: &mut SimulationReport| !report.state.is_over();
        let waited = self.changed.wait_timeout_while(self.report(), longest, is_busy);
        waited.unwrap_or_else(PoisonError::into_inner).0.clone()
    }

    pub fn enter(&self, state: JobState) {
        self.change(|report| report.state = state);
    }

    /// The listener hears of it before anybody who waits.
    fn change(&self, change: impl FnOnce(&mut SimulationReport)) {
        let mut report = self.report();
        change(&mut report);
        (self.listener)(&report);
        self.changed.notify_all();
    }

    pub fn end_before_its_turn(&self) {
        self.enter(JobState::stopped(WhyStopped::Asked));
    }

    pub fn run(&self, task: Task, simulator: &dyn Simulator) {
        if self.report().state == JobState::Waiting {
            self.enter(JobState::Running);
        }
        let mut told = Instant::now();
        let progress = |done, of| {
            let mut report = self.report();
            let Some(runs) = &mut report.runs else { return };
            (runs.done, runs.of) = (done, of);
            if told.elapsed() >= NEWS_EVERY {
                told = Instant::now();
                (self.listener)(&report);
            }
        };
        // Whoever waits for the end would wait forever otherwise.
        let end = catch_unwind(AssertUnwindSafe(|| {
            let Task { work, make_room } = task;
            let End { state, runs, kept } = work.carry_out(simulator, &self.stop, progress);
            if let Some(kept) = kept {
                *self.place_for_what_is_kept() = Some(Arc::new(kept));
                make_room();
            }
            (state, runs)
        }));
        let (state, runs) = end.unwrap_or_else(|_| {
            tracing::error!("the simulation ended with a panic");
            let error = SessionError::new(ErrorCode::Internal, "the simulation ended unexpectedly");
            (JobState::Failed { error }, None)
        });
        self.change(|report| {
            report.state = state;
            if runs.is_some() {
                report.runs = runs;
            }
        });
    }
}
