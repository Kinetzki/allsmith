use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use thiserror::Error;

pub trait Router: Send + Sync {
    /// Goes on from `last`, the result of an earlier round. Returns when the time is over or nothing is left to do.
    fn round(&self, task: &Task, last: Option<&[u8]>, time: Duration, stop: &Stop) -> Result<Round, RouterError>;
}

#[derive(Debug, Clone, Copy)]
pub struct Task<'a> {
    /// In Specctra's DSN format.
    pub board: &'a [u8],
    pub limits: Limits,
}

/// What the board asks for and its file has no words for, in nanometres.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// No track may be narrower, not even at a pad.
    pub narrowest_track: i64,
    pub copper_to_hole: i64,
    pub hole_to_hole: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Round {
    /// In Specctra's SES format, as the router wrote it. Nobody has checked it yet.
    pub result: Vec<u8>,
    /// How many connections are open, by the router's count.
    pub open: usize,
    /// How often it went through all open connections.
    pub passes: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum RouterError {
    #[error("the router cannot be started: {reason}")]
    Unavailable { reason: String },
    #[error("the router failed: {reason}")]
    Failed { reason: String },
    #[error("the router was stopped")]
    Stopped,
}

impl RouterError {
    pub(crate) fn failed(reason: impl Into<String>) -> Self {
        Self::Failed { reason: reason.into() }
    }
}

/// Ends a round from another thread. Its copies belong together.
#[derive(Debug, Clone, Default)]
pub struct Stop(Arc<AtomicBool>);

impl Stop {
    pub fn set(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub fn is_set(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}
