use std::{
    sync::{Mutex, MutexGuard, TryLockError},
    thread,
};

use crate::{Stop, process::PAUSE};

/// Lets one run follow another.
#[derive(Debug, Default)]
pub struct Turns(Mutex<()>);

/// Lasts until it is dropped.
pub struct Turn<'a>(#[expect(dead_code, reason = "only its end matters")] MutexGuard<'a, ()>);

impl Turns {
    /// Waits until nobody else has a turn. None when it is stopped before that.
    pub fn next(&self, stop: &Stop) -> Option<Turn<'_>> {
        loop {
            match self.0.try_lock() {
                _ if stop.is_set() => return None,
                Ok(turn) => return Some(Turn(turn)),
                Err(TryLockError::Poisoned(turn)) => return Some(Turn(turn.into_inner())),
                Err(TryLockError::WouldBlock) => thread::sleep(PAUSE),
            }
        }
    }
}
