use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Condvar, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use allsmith_curve_meter::measure;
use allsmith_curve_reader::{ReadError, no_solution, read};
use allsmith_deck_writer::Deck;
use allsmith_electronics_model::Measurement;
use allsmith_session::{ErrorCode, SessionError};
use allsmith_simulation_state::Measured;
use allsmith_simulator_client::{Simulator, SimulatorError, Stop};
use serde_json::json;

use crate::{JobState, SimulationReport};

/// Of the simulator's log, in an error.
const LAST_LINES: usize = 8;

pub struct Job {
    stop: Stop,
    report: Mutex<SimulationReport>,
    changed: Condvar,
}

/// What a job has to do.
pub struct Work {
    pub deck: Deck,
    pub measurements: Vec<Measurement>,
}

impl Job {
    pub fn new(report: SimulationReport) -> Self {
        Self { stop: Stop::default(), report: Mutex::new(report), changed: Condvar::new() }
    }

    pub fn report(&self) -> MutexGuard<'_, SimulationReport> {
        self.report.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn stop(&self) {
        self.stop.set();
    }

    pub fn wait(&self, longest: Duration) -> SimulationReport {
        let is_busy = |report: &mut SimulationReport| !report.state.is_over();
        let waited = self.changed.wait_timeout_while(self.report(), longest, is_busy);
        waited.unwrap_or_else(PoisonError::into_inner).0.clone()
    }

    /// On a thread of its own.
    pub fn run(&self, work: &Work, simulator: &dyn Simulator, longest: Duration) {
        // Whoever waits for the end would wait forever otherwise.
        let result = catch_unwind(AssertUnwindSafe(|| work.simulate(simulator, longest, &self.stop)));
        let state = result.unwrap_or_else(|_| {
            tracing::error!("the simulation ended with a panic");
            let error = SessionError::new(ErrorCode::Internal, "the simulation ended unexpectedly");
            Err(error)
        });
        self.report().state = match state {
            Ok(Some(measurements)) => JobState::Done { measurements },
            Ok(None) => JobState::Stopped,
            Err(error) => JobState::Failed { error },
        };
        self.changed.notify_all();
    }
}

impl Work {
    /// None when it was stopped.
    fn simulate(
        &self,
        simulator: &dyn Simulator,
        longest: Duration,
        stop: &Stop,
    ) -> Result<Option<Vec<Measured>>, SessionError> {
        let Deck { text, names, basis } = &self.deck;
        let run = match simulator.run(text, longest, stop) {
            Ok(run) => run,
            Err(SimulatorError::Stopped) => return Ok(None),
            Err(error @ SimulatorError::Unavailable { .. }) => {
                return Err(SessionError::new(ErrorCode::SimulatorUnavailable, error.to_string()));
            }
            Err(error @ SimulatorError::Failed { .. }) => {
                return Err(SessionError::new(ErrorCode::SimulatorFailed, error.to_string()));
            }
        };
        let Some(result) = run.result else {
            return Err(no_solution(&run.log, names).map_or_else(|| gave_up(&run.log), unreadable));
        };
        let curves = read(&result, &run.log, names).map_err(unreadable)?;
        Ok(Some(measure(&curves, basis, &self.measurements)))
    }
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

fn gave_up(log: &str) -> SessionError {
    tracing::error!(log, "the simulator gave up");
    let lines: Vec<&str> = log.lines().filter(|line| !line.trim().is_empty()).collect();
    let last = lines[lines.len().saturating_sub(LAST_LINES)..].join("\n");
    SessionError::new(ErrorCode::SimulatorFailed, "the simulator gave up").with_details(json!({ "log": last }))
}
