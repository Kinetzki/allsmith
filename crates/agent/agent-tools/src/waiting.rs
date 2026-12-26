//! Waits for work that goes on when a call has ended.

use std::time::{Duration, Instant};

use allsmith_session::SessionError;

use crate::{CancelFlag, errors, tool::Outcome};

/// In seconds, so that the reply is there before clients give up.
const LONGEST: u64 = 40;

/// How soon a call that was cancelled ends. The work goes on (A173).
const PAUSE: Duration = Duration::from_millis(100);

/// What an agent chose with `wait_seconds`, or the most.
pub fn longest(chosen: Option<u64>) -> Outcome<Duration> {
    match chosen.unwrap_or(LONGEST) {
        seconds @ ..=LONGEST => Ok(Duration::from_secs(seconds)),
        _ => Err(errors::invalid(format!("wait_seconds: at most {LONGEST}, then call again with the job"))),
    }
}

/// `wait` waits for the work no longer than it is told, and reports how far it is.
pub fn until_over<R>(
    longest: Duration,
    cancel: &CancelFlag,
    wait: impl Fn(Duration) -> Result<R, SessionError>,
    is_over: impl Fn(&R) -> bool,
) -> Outcome<R> {
    let start = Instant::now();
    loop {
        let report = wait(PAUSE.min(longest.saturating_sub(start.elapsed())))?;
        if is_over(&report) || start.elapsed() >= longest || cancel.is_cancelled() {
            return Ok(report);
        }
    }
}
