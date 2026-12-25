//! A router that does what a test tells it.

use std::{
    sync::{Mutex, PoisonError},
    time::Duration,
};

use crate::{Limits, Round, Router, RouterError, Stop, Task};

/// What a round was asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    pub board: Vec<u8>,
    pub limits: Limits,
    pub last: Option<Vec<u8>>,
    pub time: Duration,
}

type Answer = dyn Fn(&Call, &Stop) -> Result<Round, RouterError> + Send + Sync;

pub struct FakeRouter {
    answer: Box<Answer>,
    calls: Mutex<Vec<Call>>,
}

impl FakeRouter {
    /// The answer is asked for in each round. It can wait for the stop, as the real router would.
    pub fn new(answer: impl Fn(&Call, &Stop) -> Result<Round, RouterError> + Send + Sync + 'static) -> Self {
        Self { answer: Box::new(answer), calls: Mutex::default() }
    }

    /// Those so far, the running one included.
    pub fn calls(&self) -> Vec<Call> {
        self.calls.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

impl Router for FakeRouter {
    fn round(&self, task: &Task, last: Option<&[u8]>, time: Duration, stop: &Stop) -> Result<Round, RouterError> {
        let call = Call { board: task.board.to_vec(), limits: task.limits, last: last.map(<[u8]>::to_vec), time };
        self.calls.lock().unwrap_or_else(PoisonError::into_inner).push(call.clone());
        (self.answer)(&call, stop)
    }
}
