//! All runs of one simulation, and what they show together.

use std::{
    collections::{BTreeMap, BTreeSet},
    num::NonZeroUsize,
    sync::Arc,
};

use allsmith_curve_meter::{Runs as Several, lowest_and_highest, spread};
use allsmith_deck_writer::{Deck, DeckError, part_values, write, write_changed};
use allsmith_doc_checks::DocError;
use allsmith_electronics_model::TestSetup;
use allsmith_electronics_state::CircuitState;
use allsmith_run_planner::{Measurements, Plan, plan};
use allsmith_session::{ErrorCode, SessionError};
use allsmith_simulation_state::{AtRest, ChangedValue, Changes, Curves, Measured, Outcome};
use allsmith_simulator_client::{Simulator, Stop};
use serde_json::json;

use crate::{
    FailedRun, JobState, Runs,
    kept::{Kept, MOST_BYTES},
    simulate::{Found, NoResult, TimedSimulator},
};

/// That a report tells about.
const MOST_FAILURES: usize = 10;
/// Of the values that were different in a run that has failed.
const MOST_CHANGED: usize = 10;

/// What is simulated.
pub struct Work {
    circuit: Arc<CircuitState>,
    setup: TestSetup,
    pub plan: Plan,
    /// As it is drawn.
    pub deck: Deck,
}

/// How a simulation has ended.
pub struct End {
    pub state: JobState,
    /// None without a variation.
    pub runs: Option<Runs>,
    /// None when no run has a result.
    pub kept: Option<Kept>,
}

impl Work {
    /// What cannot be simulated is refused here, before anything runs.
    pub fn new(circuit: Arc<CircuitState>, setup: TestSetup) -> Result<Self, SessionError> {
        let deck = write(&circuit, &setup).map_err(refused)?;
        let plan = plan(&setup, &part_values(&circuit)).map_err(|error| refused(error.into()))?;
        Ok(Self { circuit, setup, plan, deck })
    }

    /// `progress` hears after each run how many are done, and how many there are.
    pub fn carry_out(self, simulator: &dyn Simulator, stop: &Stop, mut progress: impl FnMut(usize, usize)) -> End {
        let mut simulator = TimedSimulator::new(simulator, stop);
        let mut done = Done::default();
        let ended = loop {
            let Some(changes) = self.plan.next(&done.values) else { break Ok(None) };
            match self.simulate(&changes, &mut simulator) {
                Ok(found) => done.add(found, self.plan.begins_as_drawn()),
                Err(NoResult::Stopped(why)) => break Ok(Some(why)),
                // It will not be there for the others either.
                Err(NoResult::Failed(error)) if error.code == ErrorCode::SimulatorUnavailable => break Err(error),
                Err(NoResult::NoSolution { error, .. } | NoResult::Failed(error)) => {
                    done.values.push(vec![None; self.setup.measurements.len()]);
                    done.fail(error, self.plan.changed(&changes));
                }
            }
            progress(done.values.len(), self.plan.count(&done.values));
        };
        let Self { plan, deck, .. } = self;
        let runs = plan.has_variation().then(|| done.report(&plan));
        let Done { values, first, at_rest, less_exact, curves, failures, .. } = done;
        let less_exact = NonZeroUsize::new(less_exact);
        let why = match ended {
            Ok(why) => why,
            Err(error) => return End { state: JobState::Failed { error }, runs, kept: None },
        };
        let Some(first) = first else {
            let failure = failures.into_iter().next().map(|failure| failure.error);
            let state = match why {
                Some(why) => JobState::stopped(why),
                None => JobState::Failed { error: failure.expect("a plan has at least one run") },
            };
            return End { state, runs, kept: None };
        };
        let measurements = if plan.has_variation() {
            let begin_as_drawn = plan.begins_as_drawn();
            spread(&first, Several { values: &values, begin_as_drawn, are_all: why.is_none() })
        } else {
            first
        };
        let state = match why {
            Some(why) => JobState::Stopped { why, measurements, at_rest, less_exact },
            None => JobState::Done { measurements, at_rest, less_exact },
        };
        End { state, runs, kept: Some(Kept { curves, deck, plan }) }
    }

    fn simulate(&self, changes: &Changes, simulator: &mut TimedSimulator) -> Result<Found, NoResult> {
        if *changes == Changes::default() {
            return simulator.simulate(&self.deck);
        }
        let deck = write_changed(&self.circuit, &self.setup, changes);
        simulator.simulate(&deck.map_err(|error| NoResult::Failed(refused(error)))?)
    }
}

/// The runs that are over.
#[derive(Default)]
struct Done {
    values: Vec<Measurements>,
    /// What the first one that has not failed has measured.
    first: Option<Vec<Measured>>,
    /// The least certain of all.
    at_rest: Option<AtRest>,
    /// So many of them.
    less_exact: usize,
    curves: BTreeMap<usize, Curves>,
    failed: usize,
    failures: Vec<FailedRun>,
}

impl Done {
    fn add(&mut self, found: Found, begin_as_drawn: bool) {
        let Found { curves, measurements, at_rest, is_less_exact } = found;
        let value = |measured: &Measured| match measured.outcome {
            Outcome::Value(value) => Some(value),
            Outcome::Spread(_) | Outcome::NoValue(_) => None,
        };
        self.values.push(measurements.iter().map(value).collect());
        self.first.get_or_insert(measurements);
        self.at_rest = self.at_rest.max(at_rest);
        self.less_exact += usize::from(is_less_exact);
        self.curves.insert(self.values.len(), curves);
        // Nobody looks at hundreds of random curves, only at the farthest ones.
        if begin_as_drawn {
            let farthest = (0..self.values[0].len()).filter_map(|place| lowest_and_highest(&self.values, place));
            let wanted: BTreeSet<usize> = farthest.flatten().map(|found| found.run).chain([1]).collect();
            self.curves.retain(|run, _| wanted.contains(run));
        }
        let bytes: usize = self.curves.values().map(Curves::bytes).sum();
        if bytes > MOST_BYTES && self.curves.len() > 1 {
            self.curves.remove(&self.values.len());
        }
    }

    fn fail(&mut self, error: SessionError, mut changed: Vec<ChangedValue>) {
        self.failed += 1;
        if self.failures.len() < MOST_FAILURES {
            changed.truncate(MOST_CHANGED);
            self.failures.push(FailedRun { run: self.values.len(), changed, error });
        }
    }

    fn report(&self, plan: &Plan) -> Runs {
        let Self { values, failed, failures, .. } = self;
        let (done, of) = (values.len(), plan.count(values));
        Runs { done, of, failed: *failed, failures: failures.clone(), varied: plan.varied(values) }
    }
}

pub fn refused(error: DeckError) -> SessionError {
    let message = error.to_string();
    match error {
        DeckError::SetupInvalid(DocError::InvalidArgs { field, .. }) => {
            SessionError::new(ErrorCode::SetupInvalid, message).with_details(json!({ "field": field }))
        }
        DeckError::SetupInvalid(_) => SessionError::new(ErrorCode::SetupInvalid, message),
        DeckError::NothingToSimulate => SessionError::new(ErrorCode::NothingToSimulate, message),
        DeckError::TooLarge { .. } => SessionError::new(ErrorCode::TooManySteps, message),
        DeckError::ModelRefused { model, line, statement, .. } => SessionError::new(ErrorCode::ModelRefused, message)
            .with_details(json!({ "model": model, "line": line, "statement": statement })),
    }
}
