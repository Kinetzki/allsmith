//! Tells subscribers what happened.

use std::sync::{Arc, Mutex, PoisonError};

use crate::{Actor, SessionEvent};

type Listener = dyn Fn(&SessionEvent) + Send + Sync;

#[derive(Default)]
pub(crate) struct Listeners(Mutex<Vec<Arc<Listener>>>);

impl Listeners {
    pub fn add(&self, listener: Box<Listener>) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).push(listener.into());
    }

    pub fn emit(&self, event: &SessionEvent) {
        let listeners = self.0.lock().unwrap_or_else(PoisonError::into_inner).clone();
        listeners.iter().for_each(|listener| listener(event));
    }

    pub fn start_transaction(&self, actor: Actor, label: &str) -> RunningTransaction<'_> {
        self.emit(&SessionEvent::TransactionStarted { actor, label: label.to_owned() });
        RunningTransaction(self)
    }
}

/// Announces the end even when the transaction panics.
pub(crate) struct RunningTransaction<'a>(&'a Listeners);

impl Drop for RunningTransaction<'_> {
    fn drop(&mut self) {
        self.0.emit(&SessionEvent::TransactionEnded);
    }
}
