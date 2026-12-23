//! Scripts that ignored the stop signal. Their threads usually end a little later on their own.

use std::{
    sync::{Mutex, MutexGuard, PoisonError},
    thread::JoinHandle,
};

const MAX_ABANDONED: usize = 4;

static THREADS: Mutex<Vec<JoinHandle<()>>> = Mutex::new(Vec::new());

pub fn keep(thread: JoinHandle<()>) {
    still_running().push(thread);
}

/// Refusing new scripts is better than letting endless ones take every processor core.
pub fn too_many() -> bool {
    still_running().len() >= MAX_ABANDONED
}

fn still_running() -> MutexGuard<'static, Vec<JoinHandle<()>>> {
    let mut threads = THREADS.lock().unwrap_or_else(PoisonError::into_inner);
    threads.retain(|thread| !thread.is_finished());
    threads
}
