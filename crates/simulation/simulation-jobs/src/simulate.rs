//! The runs of the simulator that one calculation takes.

use std::time::{Duration, Instant};

use allsmith_curve_meter::{Settling, at_rest, is_same_state, measure, settling};
use allsmith_curve_reader::{ReadError, falling_table, no_solution, read, read_with_end};
use allsmith_deck_writer::{Deck, SwitchedOn, less_exact};
use allsmith_electronics_model::NetName;
use allsmith_session::{ErrorCode, SessionError};
use allsmith_simulation_state::{AtRest, Curves, Measured, Names, Voltages};
use allsmith_simulator_client::{Run, Simulator, SimulatorError, Stop};
use serde_json::json;

use crate::{WhyStopped, runs::refused};

/// After this a simulation is given up. The time that it waits does not count (A323).
const LONGEST: Duration = Duration::from_secs(600);
/// Of that, for switching everything on once. The simulator follows each swing of a circuit, and some swing quickly.
const LONGEST_SWITCHED_ON: Duration = Duration::from_secs(60);
/// Of the simulator's log, in an error.
const LAST_LINES: usize = 8;
/// Nets that an error names. Its details have all of them.
const MOST_NAMED: usize = 5;

pub struct Found {
    pub curves: Curves,
    pub measurements: Vec<Measured>,
    pub at_rest: Option<AtRest>,
    pub is_less_exact: bool,
}

pub enum NoResult {
    Stopped(WhyStopped),
    /// Another way could still lead to one.
    NoSolution {
        error: SessionError,
        /// In seconds, when it has begun and then no step was short enough (F62).
        time: Option<f64>,
    },
    Failed(SessionError),
}

type Result<T> = std::result::Result<T, NoResult>;

/// Where a circuit goes after everything was switched on. The voltages are those at the end, also inside models.
enum Rest {
    /// It has come to this state, and the simulator finds none beside it.
    Confirmed { state: Curves, voltages: Voltages },
    /// It has come to this state, but the simulator finds another one there.
    NotHeld(Curves),
    /// These nets still change.
    OnItsWay { nets: Vec<NetName>, voltages: Voltages },
    /// The simulator cannot work that out.
    Unknown,
}

/// What takes the simulator's result, its log and the names in them.
type Reader<T> = fn(&[u8], &str, &Names) -> std::result::Result<T, ReadError>;

/// The simulator, for as long as one simulation may take with all its runs.
pub struct TimedSimulator<'a> {
    simulator: &'a dyn Simulator,
    stop: &'a Stop,
    left: Duration,
}

impl<'a> TimedSimulator<'a> {
    pub fn new(simulator: &'a dyn Simulator, stop: &'a Stop) -> Self {
        Self { simulator, stop, left: LONGEST }
    }

    pub fn simulate(&mut self, deck: &Deck) -> Result<Found> {
        let (curves, at_rest, is_less_exact) = match &deck.switched_on {
            None => {
                let (curves, is_less_exact) = self.calculate(&deck.text, deck)?;
                (curves, None, is_less_exact)
            }
            Some(switched_on) if switched_on.is_start => {
                let (text, at_rest) = self.beginning_at_rest(deck, switched_on)?;
                let (curves, is_less_exact) = self.calculate(&text, deck)?;
                (curves, Some(at_rest), is_less_exact)
            }
            Some(switched_on) => {
                let (curves, at_rest) = self.at_rest(deck, switched_on)?;
                (curves, Some(at_rest), false)
            }
        };
        let measurements = measure(&curves, &deck.basis, &deck.asked);
        Ok(Found { curves, measurements, at_rest, is_less_exact })
    }

    /// Also says whether it is less exact than usual.
    fn calculate(&mut self, text: &str, deck: &Deck) -> Result<(Curves, bool)> {
        let mut found = self.run(text, deck, read);
        let mut is_less_exact = false;
        for text in less_exact(text) {
            let Err(NoResult::NoSolution { time: Some(_), .. }) = found else { break };
            found = self.run(&text, deck, read);
            is_less_exact = true;
        }
        Ok((found?, is_less_exact))
    }

    /// The simulator can be wrong without knowing it, so what it finds is compared with what switching on leads to.
    fn at_rest(&mut self, deck: &Deck, switched_on: &SwitchedOn) -> Result<(Curves, AtRest)> {
        let found = match self.run(&deck.text, deck, read) {
            Err(NoResult::NoSolution { error, .. }) => Err(error),
            other => Ok(other?),
        };
        match (self.come_to_rest(deck, switched_on, found.as_ref().ok())?, found) {
            (Rest::Confirmed { state, .. } | Rest::NotHeld(state), found) => {
                Ok(at_rest(found.ok(), state, &deck.basis))
            }
            (Rest::OnItsWay { nets, voltages }, _) => match self.near(&voltages, switched_on, deck)? {
                Some(state) => Ok((state, AtRest::Unconfirmed)),
                None => Err(no_rest(&nets, "still changes after a long time")),
            },
            (Rest::Unknown, Ok(found)) => Ok((found, AtRest::Unconfirmed)),
            (Rest::Unknown, Err(error)) => Err(NoResult::NoSolution { error, time: None }),
        }
    }

    /// The text of a calculation that begins at the state at rest.
    fn beginning_at_rest(&mut self, deck: &Deck, switched_on: &SwitchedOn) -> Result<(String, AtRest)> {
        match self.come_to_rest(deck, switched_on, None)? {
            Rest::Confirmed { voltages, .. } => Ok((deck.starting_from(&voltages), AtRest::BothWays)),
            Rest::OnItsWay { voltages, .. } => Ok((deck.starting_from(&voltages), AtRest::Unconfirmed)),
            Rest::Unknown => Ok((deck.text.clone(), AtRest::Unconfirmed)),
            Rest::NotHeld(_) => {
                let message = "the simulator does not stay in the state at rest that switching everything on leads to, \
                               so this calculation would begin somewhere else. Over time it can begin from zero instead";
                Err(NoResult::NoSolution { error: SessionError::new(ErrorCode::NoSolution, message), time: None })
            }
        }
    }

    /// `found` is what the simulator says without switching anything on. What seems to be at rest can also be a large
    /// capacitor that has hardly begun to change. The simulator does not find such a state, so it gets more time.
    fn come_to_rest(&mut self, deck: &Deck, switched_on: &SwitchedOn, found: Option<&Curves>) -> Result<Rest> {
        let mut rest = Rest::Unknown;
        for texts in switched_on.texts() {
            let Some((curves, voltages)) = self.switch_on(&texts, deck)? else { break };
            rest = match settling(&curves, &deck.basis) {
                Settling::AtRest(state) => {
                    let is_there = |other: &Curves| is_same_state(other, &state, &deck.basis);
                    let is_confirmed = found.is_some_and(is_there)
                        || self.near(&voltages, switched_on, deck)?.as_ref().is_none_or(is_there);
                    if is_confirmed {
                        return Ok(Rest::Confirmed { state, voltages });
                    }
                    Rest::NotHeld(state)
                }
                Settling::OnItsWay(nets) => Rest::OnItsWay { nets, voltages },
                Settling::Swings(nets) => return Err(no_rest(&nets, "goes up and down without end")),
            };
        }
        Ok(rest)
    }

    /// What the circuit does at the end of a time, by the first of these texts that has a solution.
    fn switch_on(&mut self, texts: &[String], deck: &Deck) -> Result<Option<(Curves, Voltages)>> {
        for text in texts {
            match self.run_for(LONGEST_SWITCHED_ON, text, deck, read_with_end) {
                Err(NoResult::NoSolution { .. }) => {}
                Err(NoResult::Stopped(WhyStopped::TookTooLong)) if !self.left.is_zero() => return Ok(None),
                other => return other.map(Some),
            }
        }
        Ok(None)
    }

    /// The state at rest that the simulator finds when it begins with these voltages. None when it finds none.
    fn near(&mut self, voltages: &Voltages, switched_on: &SwitchedOn, deck: &Deck) -> Result<Option<Curves>> {
        match self.run(&switched_on.at_rest_from(voltages), deck, read_with_end) {
            Err(NoResult::NoSolution { .. }) => Ok(None),
            other => other.map(|(state, _)| Some(state)),
        }
    }

    fn run<T>(&mut self, circuit: &str, deck: &Deck, read: Reader<T>) -> Result<T> {
        self.run_for(self.left, circuit, deck, read)
    }

    fn run_for<T>(&mut self, longest: Duration, circuit: &str, deck: &Deck, read: Reader<T>) -> Result<T> {
        let names = &deck.names;
        let start = Instant::now();
        let run = self.simulator.run(circuit, longest.min(self.left), self.stop);
        self.left = self.left.saturating_sub(start.elapsed());
        let Run { result, log } = run.map_err(|error| {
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
        let Some(result) = result else {
            let refused_model = || {
                let reason = "the points of a table in it do not rise with the values that it was given";
                deck.refused_at(falling_table(&log)?, reason).map(|error| NoResult::Failed(refused(error)))
            };
            let why = no_solution(&log, names).map(unreadable).or_else(refused_model);
            return Err(why.unwrap_or_else(|| {
                tracing::error!(log, "the simulator gave up");
                NoResult::Failed(failed("the simulator gave up".to_owned(), &log))
            }));
        };
        read(&result, &log, names).map_err(unreadable)
    }
}

fn unreadable(error: ReadError) -> NoResult {
    let message = error.to_string();
    match error {
        ReadError::NoSolution { places, time } => {
            let details = json!({ "places": places, "time": time });
            let error = SessionError::new(ErrorCode::NoSolution, message).with_details(details);
            NoResult::NoSolution { error, time }
        }
        ReadError::Damaged { .. } => NoResult::Failed(SessionError::new(ErrorCode::SimulatorFailed, message)),
    }
}

fn no_rest(nets: &[NetName], what: &str) -> NoResult {
    let named = nets.iter().take(MOST_NAMED).map(NetName::as_str).collect::<Vec<_>>().join(", ");
    let others = match nets.len().saturating_sub(MOST_NAMED) {
        0 => String::new(),
        others => format!(" and {others} more"),
    };
    let message = format!(
        "the circuit has no state at rest: with everything switched on, the voltage at {named}{others} {what}. \
         Simulate it over time instead, beginning from zero"
    );
    let details = json!({ "places": nets, "time": null });
    let error = SessionError::new(ErrorCode::NoSolution, message).with_details(details);
    NoResult::NoSolution { error, time: None }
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
