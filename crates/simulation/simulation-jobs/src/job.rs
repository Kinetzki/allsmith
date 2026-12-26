use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use allsmith_curve_meter::measure;
use allsmith_curve_reader::{ReadError, no_solution, read};
use allsmith_deck_writer::Deck;
use allsmith_ids::JobId;
use allsmith_session::{ErrorCode, SessionError};
use allsmith_simulation_state::{Curves, Measured};
use allsmith_simulator_client::{Simulator, SimulatorError, Stop};
use serde_json::json;

use crate::{JobState, SimulationReport, WhyStopped};

/// After this a simulation is given up. The time that it waits does not count (A323).
const LONGEST: Duration = Duration::from_secs(600);
/// Of the simulator's log, in an error.
const LAST_LINES: usize = 8;

pub struct Job {
    id: JobId,
    stop: Stop,
    report: Mutex<SimulationReport>,
    changed: Condvar,
    /// None until it is done, and again when newer ones need the room (A301).
    curves: Mutex<Option<Arc<Curves>>>,
}

/// What a job has to do.
pub struct Work {
    pub deck: Deck,
    /// Called with the curves in place, before anybody hears of the end.
    pub keep: Box<dyn Fn() + Send>,
}

type Result<T> = std::result::Result<T, NoResult>;

enum NoResult {
    Stopped(WhyStopped),
    Failed(SessionError),
}

impl Job {
    pub fn new(report: SimulationReport) -> Self {
        let id = report.job;
        let (report, curves) = (Mutex::new(report), Mutex::default());
        Self { id, stop: Stop::default(), report, changed: Condvar::new(), curves }
    }

    pub fn id(&self) -> JobId {
        self.id
    }

    pub fn report(&self) -> MutexGuard<'_, SimulationReport> {
        self.report.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn curves(&self) -> MutexGuard<'_, Option<Arc<Curves>>> {
        self.curves.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn stop(&self) {
        self.stop.set();
    }

    pub fn wait(&self, longest: Duration) -> SimulationReport {
        let is_busy = |report: &mut SimulationReport| !report.state.is_over();
        let waited = self.changed.wait_timeout_while(self.report(), longest, is_busy);
        waited.unwrap_or_else(PoisonError::into_inner).0.clone()
    }

    pub fn begin(&self) {
        self.report().state = JobState::Running;
    }

    pub fn end_before_its_turn(&self) {
        self.end(JobState::Stopped { why: WhyStopped::Asked });
    }

    fn end(&self, state: JobState) {
        self.report().state = state;
        self.changed.notify_all();
    }

    pub fn run(&self, work: &Work, simulator: &dyn Simulator) {
        self.begin();
        // Whoever waits for the end would wait forever otherwise.
        let result = catch_unwind(AssertUnwindSafe(|| {
            let (curves, measurements) = simulate(&work.deck, simulator, &self.stop)?;
            *self.curves() = Some(Arc::new(curves));
            (work.keep)();
            Ok(measurements)
        }));
        self.end(match result {
            Ok(Ok(measurements)) => JobState::Done { measurements },
            Ok(Err(NoResult::Stopped(why))) => JobState::Stopped { why },
            Ok(Err(NoResult::Failed(error))) => JobState::Failed { error },
            Err(_) => {
                tracing::error!("the simulation ended with a panic");
                let error = SessionError::new(ErrorCode::Internal, "the simulation ended unexpectedly");
                JobState::Failed { error }
            }
        });
    }
}

fn simulate(deck: &Deck, simulator: &dyn Simulator, stop: &Stop) -> Result<(Curves, Vec<Measured>)> {
    let Deck { text, names, basis, asked } = deck;
    let run = simulator.run(text, LONGEST, stop).map_err(|error| {
        let message = error.to_string();
        match error {
            SimulatorError::Stopped => NoResult::Stopped(WhyStopped::Asked),
            SimulatorError::TooLate => NoResult::Stopped(WhyStopped::TookTooLong),
            SimulatorError::Unavailable { .. } => {
                NoResult::Failed(SessionError::new(ErrorCode::SimulatorUnavailable, message))
            }
            SimulatorError::Failed { log, .. } => NoResult::Failed(failed(message, &log)),
        }
    })?;
    let gave_up = || {
        tracing::error!(log = run.log, "the simulator gave up");
        failed("the simulator gave up".to_owned(), &run.log)
    };
    let Some(result) = &run.result else {
        return Err(NoResult::Failed(no_solution(&run.log, names).map_or_else(gave_up, unreadable)));
    };
    let curves = read(result, &run.log, names).map_err(|error| NoResult::Failed(unreadable(error)))?;
    let measurements = measure(&curves, basis, asked);
    Ok((curves, measurements))
}

fn unreadable(error: ReadError) -> SessionError {
    let message = error.to_string();
    match error {
        ReadError::NoSolution { places, time } => {
            let details = json!({ "places": places, "time": time });
            SessionError::new(ErrorCode::NoSolution, message).with_details(details)
        }
        ReadError::Damaged { .. } => SessionError::new(ErrorCode::SimulatorFailed, message),
    }
}

/// With the last lines that the simulator wrote.
fn failed(message: String, log: &str) -> SessionError {
    let error = SessionError::new(ErrorCode::SimulatorFailed, message);
    let lines: Vec<&str> = log.lines().filter(|line| !line.trim().is_empty()).collect();
    if lines.is_empty() {
        return error;
    }
    let last = lines[lines.len().saturating_sub(LAST_LINES)..].join("\n");
    error.with_details(json!({ "log": last }))
}
