//! The state that only one change at a time may touch.

use std::{
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use serde_json::json;

use crate::{
    Actor, ChangeOutcome, ErrorCode, SessionError, Warning,
    history::{Direction, History},
    model::Model,
    persistence::Persistence,
    published::{Position, Published, snapshot},
};

pub(crate) struct Writer {
    pub model: Model,
    pub revision: u64,
    pub dirty: bool,
    pub history: History,
    pub persistence: Persistence,
}

/// Every later session starts higher, so a revision that an agent read in an earlier one never
/// looks current again.
fn first_revision() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64
}

impl Writer {
    pub fn new(model: Model, persistence: Persistence) -> Self {
        Self { model, revision: first_revision(), dirty: false, history: History::default(), persistence }
    }

    pub fn published(&self) -> Published {
        let step = |direction| self.history.next(direction).map(|change| change.step.clone());
        let position = Position {
            revision: self.revision,
            dirty: self.dirty,
            unprotected: self.dirty && self.persistence.is_behind(),
            undo: step(Direction::Undo),
            redo: step(Direction::Redo),
        };
        Published {
            snapshot: Arc::new(snapshot(&self.model, position)),
            model: self.model.clone(),
            recovery: self.persistence.recovery(),
        }
    }

    /// Agents must say which revision they read. Users see every change as it happens.
    pub fn check_base(&self, actor: Actor, base: Option<u64>) -> Result<(), SessionError> {
        match base {
            None if actor == Actor::Agent => {
                Err(SessionError::new(ErrorCode::InvalidArgs, "base_revision is required")
                    .with_details(json!({ "field": "base_revision" })))
            }
            Some(base) if base != self.revision => {
                let message = format!("the project is no longer at revision {base}; read it again");
                Err(SessionError::new(ErrorCode::StaleRevision, message)
                    .with_details(json!({ "current_revision": self.revision })))
            }
            _ => Ok(()),
        }
    }
}

pub(crate) fn outcome(before: &Model, after: &Model, revision: u64, warnings: Vec<Warning>) -> ChangeOutcome {
    ChangeOutcome {
        revision,
        changed: after.changes_since(before),
        failures: after.failures(),
        skipped: after.skipped(),
        warnings,
        left_out: Vec::new(),
    }
}
