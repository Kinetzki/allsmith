use std::time::Instant;

use crate::{CancelFlag, Limits, ScriptError};

/// Says whether a running script has to end, and why.
#[derive(Debug, Clone)]
pub struct StopSignal {
    limits: Limits,
    started: Instant,
    cancel: CancelFlag,
}

impl StopSignal {
    pub fn new(limits: Limits, cancel: CancelFlag) -> Self {
        Self { limits, started: Instant::now(), cancel }
    }

    pub fn reason(&self) -> Option<ScriptError> {
        if self.cancel.is_cancelled() {
            Some(ScriptError::Cancelled)
        } else if self.started.elapsed() >= self.limits.time {
            Some(ScriptError::Timeout { limit: self.limits.time })
        } else {
            None
        }
    }
}
